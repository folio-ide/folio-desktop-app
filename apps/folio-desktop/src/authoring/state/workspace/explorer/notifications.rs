use crate::authoring::file_tree::FileTree;
use crate::shell::FolioShell;
use folio_authoring::workspace::copy_path_recursively;
use folio_settings::config::PdfProjectConfig;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::gpui::{Anchor, Context, IntoElement as _, Window};
use std::path::PathBuf;

impl FolioShell {
    pub(super) fn push_undo_delete_notification(
        &self,
        rel_target: PathBuf,
        backup_path: PathBuf,
        prev_manifest_files: Option<Vec<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct UndoDeleteNotification;
        let name = rel_target.file_name().map_or_else(
            || rel_target.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let title = self
            .t(&LocalizedMessage::new(keys::EXPLORER_DELETED_TITLE).with_arg("name", name))
            .to_string();
        let desc = self
            .t(&LocalizedMessage::new(keys::EXPLORER_DELETED_DESC))
            .to_string();
        let undo_lbl = self
            .t(&LocalizedMessage::new(keys::EXPLORER_UNDO_DELETE))
            .to_string();
        let shell_weak = cx.entity().downgrade();

        let notification = Notification::new()
            .id::<UndoDeleteNotification>()
            .with_type(NotificationType::Info)
            .placement(Anchor::BottomRight)
            .title(title)
            .message(desc)
            .content(move |_, _, cx| {
                let shell_weak = shell_weak.clone();
                let rel_target = rel_target.clone();
                let backup_path = backup_path.clone();
                let prev_files = prev_manifest_files.clone();
                let notif_entity = cx.entity();
                Button::new("explorer-undo-delete-btn")
                    .outline()
                    .xsmall()
                    .label(undo_lbl.clone())
                    .on_click(move |_, win, app| {
                        let rel = rel_target.clone();
                        let bak = backup_path.clone();
                        let prev = prev_files.clone();
                        let _ = shell_weak.update(app, |shell, cx| {
                            if let Some(ws) = &mut shell.workspace {
                                let restored_abs = ws.root().join(&rel);
                                if copy_path_recursively(&bak, &restored_abs).is_ok() {
                                    if let Some(files) = prev {
                                        let mut cfg =
                                            PdfProjectConfig::load_for_workspace(ws.root())
                                                .unwrap_or_default();
                                        cfg.files = files;
                                        let _ = cfg.save_for_workspace(ws.root());
                                    }
                                    let _ = ws.refresh_index();
                                    shell.file_tree = FileTree::from_workspace(ws);
                                    shell.sync_explorer_tree(cx);
                                    shell.reload_project_order_items();
                                    shell.prepare_pdf_bundle_state();
                                    shell.expand_ancestors_of(&rel);
                                    if restored_abs.is_file() {
                                        shell.open_document_path(&rel, win, cx);
                                    }
                                    shell.refresh_git_data(cx);
                                    cx.notify();
                                }
                            }
                            if let Some(parent) = bak.parent() {
                                folio_authoring::workspace::remove_dir_tree(parent);
                            }
                        });
                        notif_entity.update(app, |notif, cx| notif.dismiss(win, cx));
                    })
                    .into_any_element()
            });
        window.push_notification(notification, cx);
    }

    pub(super) fn notify_manual_order_added(
        &self,
        file_name: &str,
        folder_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct ManualOrderAddedNotification;
        let title = self
            .t(
                &LocalizedMessage::new(keys::EXPLORER_MANUAL_ORDER_ADDED_TITLE)
                    .with_arg("folder", folder_name.to_owned()),
            )
            .to_string();
        let desc = self
            .t(
                &LocalizedMessage::new(keys::EXPLORER_MANUAL_ORDER_ADDED_DESC)
                    .with_arg("name", file_name.to_owned()),
            )
            .to_string();
        let view_lbl = self
            .t(&LocalizedMessage::new(keys::PROJ_FILES_VIEW_ORDER))
            .to_string();
        let shell_weak = cx.entity().downgrade();
        let notification = Notification::new()
            .id::<ManualOrderAddedNotification>()
            .with_type(NotificationType::Info)
            .placement(Anchor::BottomRight)
            .title(title)
            .message(desc)
            .content(move |_, _, cx| {
                let shell_weak = shell_weak.clone();
                let notif_entity = cx.entity();
                Button::new("explorer-manual-order-view-btn")
                    .outline()
                    .xsmall()
                    .label(view_lbl.clone())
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

    pub(super) fn notify_duplicate_name(&self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        struct DuplicateNameNotification;
        let title = self
            .t(&LocalizedMessage::new(keys::EXPLORER_DUPLICATE_NAME_TITLE))
            .to_string();
        let desc = self
            .t(
                &LocalizedMessage::new(keys::EXPLORER_DUPLICATE_NAME_DESC)
                    .with_arg("name", name.to_owned()),
            )
            .to_string();
        let notification = Notification::new()
            .id::<DuplicateNameNotification>()
            .with_type(NotificationType::Warning)
            .placement(Anchor::BottomRight)
            .title(title)
            .message(desc);
        window.push_notification(notification, cx);
    }
}
