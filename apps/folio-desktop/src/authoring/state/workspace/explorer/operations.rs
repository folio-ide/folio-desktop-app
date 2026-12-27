use super::is_already_exists_error;
use folio_authoring::workspace::{sync_manifest_on_delete, sync_manifest_on_rename};
use crate::authoring::file_tree::FileTree;
use crate::shell::FolioShell;
use folio_settings::config::PdfProjectConfig;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::gpui::{Context, ParentElement as _, Styled as _, Window, div, px};
use std::path::{Path, PathBuf};

impl FolioShell {
    pub(crate) fn duplicate_explorer_file(
        &mut self,
        rel_path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer_context_menu = None;
        let Some(ws) = &mut self.workspace else {
            return;
        };
        let stem = rel_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("copy");
        let ext = rel_path.extension().and_then(|e| e.to_str());
        let parent = rel_path.parent().unwrap_or_else(|| Path::new(""));
        let mut candidate = std::path::PathBuf::new();
        for n in 1..=99 {
            let suffix = if n == 1 {
                "copy".to_owned()
            } else {
                format!("copy-{n}")
            };
            let fname = match ext {
                Some(e) => format!("{stem}-{suffix}.{e}"),
                None => format!("{stem}-{suffix}"),
            };
            let rel = if parent.as_os_str().is_empty() {
                std::path::PathBuf::from(fname)
            } else {
                parent.join(fname)
            };
            if !ws.root().join(&rel).exists() {
                candidate = rel;
                break;
            }
        }
        if candidate.as_os_str().is_empty() {
            return;
        }
        let Ok(bytes) = std::fs::read(ws.root().join(rel_path)) else {
            return;
        };
        if let Err(err) = std::fs::write(ws.root().join(&candidate), bytes) {
            self.status_error = Some(err.to_string());
            cx.notify();
            return;
        }
        let _ = ws.refresh_index();
        self.file_tree = FileTree::from_workspace(ws);
        self.sync_explorer_tree(cx);
        self.open_document_path(&candidate, window, cx);
        self.refresh_git_data(cx);
        cx.notify();
    }

    pub(crate) fn reveal_in_file_manager(&mut self, rel_path: &Path, cx: &mut Context<Self>) {
        self.explorer_context_menu = None;
        if let Some(ws) = &self.workspace {
            let abs = ws.root().join(rel_path);
            let dir = if abs.is_dir() {
                abs
            } else {
                abs.parent().map_or_else(|| ws.root().to_path_buf(), Path::to_path_buf)
            };
            cx.open_url(&folio_kernel::path_to_file_uri(&dir));
        }
        cx.notify();
    }

    pub(crate) fn move_explorer_path(
        &mut self,
        from_rel: &Path,
        from_is_dir: bool,
        target_dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = from_rel.file_name() else {
            return;
        };
        let to_rel = if target_dir.as_os_str().is_empty() {
            PathBuf::from(name)
        } else {
            target_dir.join(name)
        };
        if to_rel == from_rel || (from_is_dir && target_dir.starts_with(from_rel)) {
            return;
        }
        let Some(ws) = &mut self.workspace else {
            return;
        };
        match ws.rename_path(from_rel, &to_rel) {
            Ok(()) => {
                let ws_root = ws.root().to_path_buf();
                sync_manifest_on_rename(&ws_root, from_rel, &to_rel, from_is_dir);
                self.file_tree = FileTree::from_workspace(ws);
                self.status_error = None;
                self.sync_explorer_tree(cx);
                self.reload_project_order_items();
                self.prepare_pdf_bundle_state();
                self.expand_ancestors_of(&to_rel);
                self.close_tabs_matching_path(from_rel, from_is_dir, window, cx);
                if !from_is_dir {
                    self.open_document_path(&to_rel, window, cx);
                }
                self.refresh_git_data(cx);
            }
            Err(err) => {
                let err_msg = err.to_string();
                let is_dup = is_already_exists_error(&err);
                self.status_error = Some(err_msg);
                if is_dup {
                    self.notify_duplicate_name(&name.to_string_lossy(), window, cx);
                }
            }
        }
        cx.notify();
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn request_delete_explorer_path(
        &mut self,
        target: &Path,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer_context_menu = None;
        if !self.config.general.confirm_before_delete {
            self.execute_delete_with_undo(target, is_dir, window, cx);
            cx.notify();
            return;
        }

        self.explorer_delete_skip_confirm = false;
        let shell_for_dialog = cx.entity();
        let target_for_dialog = target.to_path_buf();
        window.open_dialog(cx, move |dialog, _, cx| {
            let shell = shell_for_dialog.clone();
            let this = shell.read(cx);
            let name = target_for_dialog.file_name().map_or_else(
                || target_for_dialog.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let confirm_msg = if is_dir {
                let count = this
                    .workspace
                    .as_ref()
                    .and_then(|ws| std::fs::read_dir(ws.root().join(&target_for_dialog)).ok())
                    .map_or(0, Iterator::count);
                this.t(
                    &LocalizedMessage::new(keys::EXPLORER_DELETE_FOLDER_MSG)
                        .with_arg("name", name)
                        .with_arg("count", i64::try_from(count).unwrap_or(i64::MAX)),
                )
            } else {
                this.t(&LocalizedMessage::new(keys::EXPLORER_DELETE_FILE_MSG).with_arg("name", name))
            };
            let desc = this.t(&LocalizedMessage::new(keys::EXPLORER_DELETED_DESC));
            let skip_lbl = this.t(&LocalizedMessage::new(keys::EXPLORER_DELETE_SKIP_CONFIRM));
            let cancel_lbl = this.t(&LocalizedMessage::new(keys::EXPLORER_CANCEL_BTN));
            let delete_lbl = this.t(&LocalizedMessage::new(keys::EXPLORER_DELETE_BTN));
            let skip_checked = this.explorer_delete_skip_confirm;

            let shell_check = shell.clone();
            let shell_confirm = shell.clone();
            let target_confirm = target_for_dialog.clone();

            dialog
                .w(px(420.0))
                .title(confirm_msg)
                .child(
                    div()
                        .w_full()
                        .v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(desc),
                        )
                        .child(
                            Checkbox::new("explorer-delete-skip-confirm")
                                .checked(skip_checked)
                                .label(skip_lbl)
                                .on_click(move |checked: &bool, _, app| {
                                    shell_check.update(app, |s, cx| {
                                        s.explorer_delete_skip_confirm = *checked;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .footer(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("explorer-delete-cancel")
                                .ghost()
                                .small()
                                .label(cancel_lbl)
                                .on_click(move |_, win, app| {
                                    win.close_dialog(app);
                                }),
                        )
                        .child(
                            Button::new("explorer-delete-confirm")
                                .danger()
                                .small()
                                .label(delete_lbl)
                                .on_click(move |_, win, app| {
                                    let target_del = target_confirm.clone();
                                    shell_confirm.update(app, |s, cx| {
                                        if s.explorer_delete_skip_confirm {
                                            s.config.general.confirm_before_delete = false;
                                            s.explorer_delete_skip_confirm = false;
                                            s.persist_config();
                                        }
                                        s.execute_delete_with_undo(&target_del, is_dir, win, cx);
                                        cx.notify();
                                    });
                                    win.close_dialog(app);
                                }),
                        ),
                )
        });
        cx.notify();
    }

    fn execute_delete_with_undo(
        &mut self,
        target: &Path,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = &mut self.workspace else {
            return;
        };
        let ws_root = ws.root().to_path_buf();
        let abs_src = ws_root.join(target);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let backup_root = std::env::temp_dir().join(format!(
            "folio-trash-{}-{stamp}",
            std::process::id()
        ));
        let backup_path = backup_root.join(
            target
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("item")),
        );
        let backed_up = copy_path_recursively(&abs_src, &backup_path).is_ok();
        let prev_manifest_files = PdfProjectConfig::load_for_workspace(&ws_root)
            .ok()
            .map(|c| c.files);

        match ws.delete_path(target) {
            Ok(()) => {
                sync_manifest_on_delete(&ws_root, target, is_dir);
                self.file_tree = FileTree::from_workspace(ws);
                self.explorer_prompt = None;
                self.status_error = None;
                self.sync_explorer_tree(cx);
                self.reload_project_order_items();
                self.prepare_pdf_bundle_state();
                self.close_tabs_matching_path(target, is_dir, window, cx);
                self.refresh_git_data(cx);

                if backed_up {
                    self.push_undo_delete_notification(
                        target.to_path_buf(),
                        backup_path,
                        prev_manifest_files,
                        window,
                        cx,
                    );
                }
            }
            Err(err) => {
                let _ = std::fs::remove_dir_all(&backup_root);
                self.status_error = Some(err.to_string());
            }
        }
    }
}

pub(super) fn copy_path_recursively(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_path_recursively(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
        Ok(())
    }
}
