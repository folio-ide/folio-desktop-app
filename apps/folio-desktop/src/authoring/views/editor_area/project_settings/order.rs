use std::collections::HashSet;

use crate::shell::FolioShell;
use folio_authoring::workspace::{
    ProjectOrderFileItem, build_order_item, compare_by_part_and_name,
    find_duplicate_numbered_pair, is_orderable_doc_path,
};
use folio_settings::config::PdfProjectConfig;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::gpui::{Anchor, Context, IntoElement as _, PathPromptOptions, Window};

impl FolioShell {
    /// Opens Project Settings (`Archivos y orden`).
    pub(crate) fn open_project_settings(&mut self, cx: &mut Context<Self>) {
        self.project_settings_open = true;
        self.bibliography_studio_open = false;
        self.diagrams_studio_open = false;
        self.assets_catalog_open = false;
        self.doc_viewer_open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;

        self.reload_project_order_items();
        cx.notify();
    }

    pub(crate) fn reload_project_order_items(&mut self) {
        self.project_files_dirty = false;
        self.project_files_highlight = None;
        self.project_files_pending_note = None;

        let Some(ws) = self.workspace.as_ref() else {
            self.project_files_items.clear();
            return;
        };

        let root = ws.root();
        let manifest = PdfProjectConfig::load_for_workspace(root).unwrap_or_default();
        let has_manifest_files = !manifest.files.is_empty();
        let mut seen = HashSet::new();
        let mut items = Vec::new();

        for rel in &manifest.files {
            let norm = rel.replace('\\', "/");
            if seen.insert(norm.clone()) && root.join(&norm).is_file() {
                items.push(build_order_item(root, &norm, true));
            }
        }

        let mut discovered: Vec<String> = ws
            .entries()
            .filter_map(|entry| {
                let rel = entry.relative_path().to_string_lossy().replace('\\', "/");
                if is_orderable_doc_path(&rel) && !seen.contains(&rel) {
                    Some(rel)
                } else {
                    None
                }
            })
            .collect();
        discovered.sort_by(|a, b| compare_by_part_and_name(a, b));

        for rel in discovered {
            if seen.insert(rel.clone()) {
                items.push(build_order_item(root, &rel, !has_manifest_files));
            }
        }

        self.project_files_items = items;
    }

    pub(super) fn move_project_order_item(
        &mut self,
        from_idx: usize,
        to_idx: usize,
        cx: &mut Context<Self>,
    ) {
        if from_idx >= self.project_files_items.len()
            || to_idx >= self.project_files_items.len()
            || from_idx == to_idx
        {
            return;
        }
        let item = self.project_files_items.remove(from_idx);
        let moved_title = item.display_title.clone();
        let moved_rel = item.rel_path.clone();
        self.project_files_items.insert(to_idx, item);

        let next_title = self
            .project_files_items
            .get(to_idx + 1)
            .map(|n| n.display_title.clone());

        self.project_files_dirty = true;
        self.project_files_highlight = Some(moved_rel);
        self.project_files_pending_note = Some(if let Some(target) = next_title {
            self.t(
                &LocalizedMessage::new(keys::PROJ_FILES_PENDING_BEFORE)
                    .with_arg("moved", moved_title)
                    .with_arg("target", target),
            )
            .to_string()
        } else {
            self.t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_TITLE))
                .to_string()
        });
        cx.notify();
    }

    pub(super) fn toggle_project_order_item(
        &mut self,
        idx: usize,
        included: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.project_files_items.get_mut(idx) else {
            return;
        };
        item.included = included;
        self.project_files_highlight = Some(item.rel_path.clone());
        self.project_files_dirty = true;
        if self.project_files_pending_note.is_none() {
            self.project_files_pending_note = Some(
                self.t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_TITLE))
                    .to_string(),
            );
        }
        cx.notify();
    }

    pub(super) fn apply_project_file_order(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let root = ws.root().to_path_buf();
        let mut manifest = PdfProjectConfig::load_for_workspace(&root).unwrap_or_default();
        let prev_files = manifest.files.clone();
        let summary = self.project_files_pending_note.clone().unwrap_or_else(|| {
            self.t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_TITLE))
                .to_string()
        });
        manifest.files = self
            .project_files_items
            .iter()
            .filter(|item| item.included)
            .map(|item| item.rel_path.clone())
            .collect();
        let _ = manifest.save_for_workspace(&root);

        self.project_files_dirty = false;
        self.project_files_pending_note = None;
        self.project_files_highlight = None;
        self.prepare_pdf_bundle_state();
        self.push_order_applied_notification(&summary, prev_files, window, cx);
        cx.notify();
    }

    pub(super) fn reset_project_order_to_name(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let root = ws.root().to_path_buf();
        let mut manifest = PdfProjectConfig::load_for_workspace(&root).unwrap_or_default();
        let prev_files = manifest.files.clone();

        self.project_files_items
            .sort_by(|a, b| compare_by_part_and_name(&a.rel_path, &b.rel_path));
        manifest.files = self
            .project_files_items
            .iter()
            .filter(|item| item.included)
            .map(|item| item.rel_path.clone())
            .collect();
        let _ = manifest.save_for_workspace(&root);

        self.project_files_dirty = false;
        self.project_files_pending_note = None;
        self.project_files_highlight = None;
        self.prepare_pdf_bundle_state();
        let summary = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_RESET_ALPHA))
            .to_string();
        self.push_order_applied_notification(&summary, prev_files, window, cx);
        cx.notify();
    }

    fn push_order_applied_notification(
        &self,
        title: &str,
        prev_files: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct OrderAppliedNotification;
        let sub = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_APPLIED_SUBTITLE))
            .to_string();
        let undo_lbl = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_UNDO))
            .to_string();
        let shell_weak = cx.entity().downgrade();

        let notification = Notification::new()
            .id::<OrderAppliedNotification>()
            .with_type(NotificationType::Success)
            .placement(Anchor::BottomRight)
            .title(title.to_owned())
            .message(sub)
            .content(move |_, _, cx| {
                let shell_weak = shell_weak.clone();
                let prev = prev_files.clone();
                let notif_entity = cx.entity();
                Button::new("project-order-undo-btn")
                    .outline()
                    .xsmall()
                    .label(undo_lbl.clone())
                    .on_click(move |_, win, app| {
                        let prev = prev.clone();
                        let _ = shell_weak.update(app, |shell, cx| {
                            if let Some(ws) = shell.workspace.as_ref() {
                                let root = ws.root().to_path_buf();
                                let mut manifest =
                                    PdfProjectConfig::load_for_workspace(&root).unwrap_or_default();
                                manifest.files = prev;
                                let _ = manifest.save_for_workspace(&root);
                                shell.reload_project_order_items();
                                shell.prepare_pdf_bundle_state();
                                cx.notify();
                            }
                        });
                        notif_entity.update(app, |notif, cx| notif.dismiss(win, cx));
                    })
                    .into_any_element()
            });
        window.push_notification(notification, cx);
    }

    /// Checks for multiple files sharing a leading numeric prefix in the same folder and warns via `Notification`.
    pub(crate) fn notify_duplicate_numbered_files(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct DuplicateOrderNumberNotification;

        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let mut entries: Vec<String> = ws
            .entries()
            .filter_map(|e| {
                let rel = e.relative_path().to_string_lossy().replace('\\', "/");
                is_orderable_doc_path(&rel).then_some(rel)
            })
            .collect();
        entries.sort();

        let Some((num, first, second)) = find_duplicate_numbered_pair(&entries) else {
            return;
        };

        let title = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_DUP_TITLE).with_arg("num", num))
            .to_string();
        let desc = self
            .t(
                &LocalizedMessage::new(keys::PROJ_FILES_DUP_DESC)
                    .with_arg("first", first)
                    .with_arg("second", second),
            )
            .to_string();
        let btn_lbl = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_VIEW_ORDER))
            .to_string();
        let shell_weak = cx.entity().downgrade();

        let notification = Notification::new()
            .id::<DuplicateOrderNumberNotification>()
            .with_type(NotificationType::Warning)
            .placement(Anchor::BottomRight)
            .title(title)
            .message(desc)
            .content(move |_, _, cx| {
                let shell_weak = shell_weak.clone();
                let notif_entity = cx.entity();
                Button::new("project-order-dup-view-btn")
                    .outline()
                    .xsmall()
                    .label(btn_lbl.clone())
                    .on_click(move |_, win, app| {
                        let _ = shell_weak.update(app, |shell, cx| {
                            shell.open_project_settings(cx);
                        });
                        notif_entity.update(app, |notif, cx| notif.dismiss(win, cx));
                    })
                    .into_any_element()
            });
        window.push_notification(notification, cx);
    }

    pub(super) fn prompt_add_order_file(window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let _ = this.update_in(cx, |shell, _, cx| {
                let Some(ws) = shell.workspace.as_ref() else {
                    return;
                };
                let root = ws.root().to_path_buf();
                let mut added_any = false;
                for abs in paths {
                    if let Ok(rel_path) = abs.strip_prefix(&root) {
                        let rel = rel_path.to_string_lossy().replace('\\', "/");
                        if is_orderable_doc_path(&rel) {
                            if let Some(existing) = shell
                                .project_files_items
                                .iter_mut()
                                .find(|item| item.rel_path == rel)
                            {
                                existing.included = true;
                            } else {
                                shell
                                    .project_files_items
                                    .push(build_order_item(&root, &rel, true));
                            }
                            shell.project_files_highlight = Some(rel);
                            added_any = true;
                        }
                    }
                }
                if added_any {
                    shell.project_files_dirty = true;
                    shell.project_files_pending_note = Some(
                        shell
                            .t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_TITLE))
                            .to_string(),
                    );
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

