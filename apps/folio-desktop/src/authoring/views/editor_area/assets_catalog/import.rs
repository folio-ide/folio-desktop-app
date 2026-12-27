use super::{AssetCatalogItem, scan_workspace_assets};
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::gpui::{Context, ParentElement as _, Styled as _, Window, div, px};
use std::path::{Path, PathBuf};

const SUPPORTED_IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "svg", "gif"];

impl FolioShell {
    pub(crate) fn start_pick_and_import_image(
        &self,
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let target_dir = target_rel_dir.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |shell, win, cx| {
                shell.import_external_image_paths(
                    &paths,
                    &target_dir,
                    insert_into_active_editor,
                    win,
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn import_external_image_paths(
        &mut self,
        paths: &[PathBuf],
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let dest_dir = if target_rel_dir.is_empty() {
            ws_root.join("assets")
        } else {
            ws_root.join(target_rel_dir)
        };
        let _ = std::fs::create_dir_all(&dest_dir);

        for src_path in paths {
            let ext = src_path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let file_name = src_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !SUPPORTED_IMAGE_EXTS.contains(&ext.as_str()) {
                let title = self.t(&LocalizedMessage::new(keys::ASSETS_IMPORT_UNSUPPORTED_TITLE));
                let detail = self.t(
                    &LocalizedMessage::new(keys::ASSETS_IMPORT_UNSUPPORTED_DETAIL)
                        .with_arg("file", file_name)
                        .with_arg("formats", SUPPORTED_IMAGE_EXTS.join(", ")),
                );
                window.push_notification(Notification::error(detail).title(title), cx);
                continue;
            }

            let dest_path = dest_dir.join(&file_name);
            if dest_path.exists() {
                self.open_image_conflict_dialog(
                    src_path.clone(),
                    dest_dir.clone(),
                    file_name,
                    target_rel_dir.to_owned(),
                    insert_into_active_editor,
                    window,
                    cx,
                );
            } else if std::fs::copy(src_path, &dest_path).is_ok() {
                self.finish_image_import(
                    &dest_path,
                    target_rel_dir,
                    insert_into_active_editor,
                    window,
                    cx,
                );
            }
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn open_image_conflict_dialog(
        &self,
        src_path: PathBuf,
        dest_dir: PathBuf,
        file_name: String,
        target_rel_dir: String,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_TITLE));
        let desc = self.t(
            &LocalizedMessage::new(keys::ASSETS_CONFLICT_DETAIL)
                .with_arg("file", file_name.clone())
                .with_arg(
                    "dest",
                    if target_rel_dir.is_empty() {
                        "assets".to_owned()
                    } else {
                        target_rel_dir.clone()
                    },
                ),
        );
        let replace_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_REPLACE));
        let keep_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_KEEP_BOTH));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh1 = shell_ent.clone();
            let sh2 = shell_ent.clone();
            let s1 = src_path.clone();
            let d1 = dest_dir.join(&file_name);
            let t1 = target_rel_dir.clone();
            let s2 = src_path.clone();
            let d2 = unique_dest_path(&dest_dir, &file_name);
            let t2 = target_rel_dir.clone();

            dialog
                .w(px(440.))
                .title(title.clone())
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(desc.clone()),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("img-conflict-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("img-conflict-keep")
                                .outline()
                                .label(keep_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::copy(&s2, &d2).is_ok() {
                                        sh2.update(cx, |s, cx| {
                                            s.finish_image_import(
                                                &d2,
                                                &t2,
                                                insert_into_active_editor,
                                                win,
                                                cx,
                                            );
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("img-conflict-replace")
                                .primary()
                                .label(replace_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::copy(&s1, &d1).is_ok() {
                                        sh1.update(cx, |s, cx| {
                                            s.finish_image_import(
                                                &d1,
                                                &t1,
                                                insert_into_active_editor,
                                                win,
                                                cx,
                                            );
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn finish_image_import(
        &mut self,
        dest_path: &Path,
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ws) = &self.workspace {
            self.assets_catalog_items = scan_workspace_assets(ws.root());
        }
        self.refresh_assets_usages_async(cx);
        let fname = dest_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dest_lbl = if target_rel_dir.is_empty() {
            "assets"
        } else {
            target_rel_dir
        };
        let msg = self.t(
            &LocalizedMessage::new(keys::ASSETS_IMPORT_ADDED_TOAST)
                .with_arg("file", fname.clone())
                .with_arg("dest", dest_lbl.to_owned()),
        );
        window.push_notification(Notification::success(msg), cx);

        if insert_into_active_editor
            && let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf())
            && let Ok(rel) = dest_path.strip_prefix(&ws_root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let doc_dir = self
                .active_doc()
                .and_then(|d| Path::new(d.as_str()).parent().map(Path::to_path_buf));
            let final_ref = if let Some(dir) = doc_dir.filter(|d| !d.as_os_str().is_empty()) {
                format!("{}{}", "../".repeat(dir.components().count()), rel_str)
            } else {
                rel_str
            };
            let snippet = format!("![{fname}]({final_ref})");
            if let Some(pid) = self.pane_tree.focused()
                && let Some(pe) = self.pane_editors.get(&pid)
            {
                pe.editor.update(cx, |st, cx| {
                    st.insert(&snippet, window, cx);
                });
            }
        }
        cx.notify();
    }

    pub(super) fn request_delete_asset(
        &mut self,
        item: &AssetCatalogItem,
        usages: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if usages.is_empty() {
            if std::fs::remove_file(&item.abs_path).is_ok() {
                if let Some(ws) = &self.workspace {
                    self.assets_catalog_items = scan_workspace_assets(ws.root());
                }
                self.refresh_assets_usages_async(cx);
                cx.notify();
            }
            return;
        }

        let title = self.t(&LocalizedMessage::new(keys::ASSETS_DELETE_IN_USE_TITLE));
        let desc = self.t(
            &LocalizedMessage::new(keys::ASSETS_DELETE_IN_USE_DETAIL)
                .with_arg("file", item.rel_path.clone())
                .with_arg("places", usages.join(", ")),
        );
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_DELETE_CONFIRM));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let abs = item.abs_path.clone();
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let path = abs.clone();
            dialog
                .w(px(440.))
                .title(title.clone())
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(desc.clone()),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("asset-del-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("asset-del-confirm")
                                .primary()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::remove_file(&path).is_ok() {
                                        sh.update(cx, |s, cx| {
                                            if let Some(ws) = &s.workspace {
                                                s.assets_catalog_items =
                                                    scan_workspace_assets(ws.root());
                                            }
                                            s.refresh_assets_usages_async(cx);
                                            cx.notify();
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }
}

fn unique_dest_path(dir: &Path, file_name: &str) -> PathBuf {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut n = 2usize;
    loop {
        let cand_name = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let cand = dir.join(cand_name);
        if !cand.exists() {
            return cand;
        }
        n += 1;
    }
}
