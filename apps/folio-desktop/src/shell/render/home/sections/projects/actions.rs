use super::super::super::super::*;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::gpui::PathPromptOptions;

impl FolioShell {
    pub(crate) fn remove_recent_project(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = self
            .config
            .general
            .recent_workspaces
            .iter()
            .position(|p| p == path)
        else {
            return;
        };
        let removed_path = self.config.general.recent_workspaces.remove(pos);
        if self.home_selected_project.as_deref() == Some(path) {
            self.home_selected_project = None;
        }
        let _ = self.config.save_global();
        cx.notify();

        let name = removed_path.file_name().map_or_else(
            || removed_path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let title = self.t(
            &LocalizedMessage::new(keys::HOME_PROJECTS_REMOVED_TITLE).with_arg("name", name),
        );
        let desc = self.t(
            &LocalizedMessage::new(keys::HOME_PROJECTS_REMOVED_DESC)
                .with_arg("path", removed_path.display().to_string()),
        );
        let undo_label = self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_REMOVED_UNDO));
        let shell_entity = cx.entity();
        let restore_path = removed_path.clone();

        let notif = Notification::success(desc).title(title).action(move |_, _, cx| {
            let shell = shell_entity.clone();
            let path_to_restore = restore_path.clone();
            let n_entity = cx.entity();
            Button::new("recent-removed-undo")
                .outline()
                .xsmall()
                .label(undo_label.clone())
                .on_click(move |_, _win, cx| {
                    shell.update(cx, |s, cx| {
                        if !s.config.general.recent_workspaces.contains(&path_to_restore) {
                            let idx = pos.min(s.config.general.recent_workspaces.len());
                            s.config
                                .general
                                .recent_workspaces
                                .insert(idx, path_to_restore.clone());
                            let _ = s.config.save_global();
                            cx.notify();
                        }
                    });
                    n_entity.update(cx, |toast, cx| {
                        toast.dismiss(_win, cx);
                    });
                })
        });
        window.push_notification(notif, cx);
    }

    pub(crate) fn relocate_missing_project(
        &mut self,
        old_path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt_title = self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_MISSING_LOCATE_BTN));
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt_title),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(new_path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |shell, window, cx| {
                if let Some(pos) = shell
                    .config
                    .general
                    .recent_workspaces
                    .iter()
                    .position(|p| p == &old_path)
                {
                    shell.config.general.recent_workspaces[pos] = new_path.clone();
                } else {
                    shell.config.general.record_recent_workspace(&new_path);
                }
                if shell.home_selected_project.as_deref() == Some(old_path.as_path()) {
                    shell.home_selected_project = Some(new_path.clone());
                }
                let _ = shell.config.save_global();
                shell.ensure_home_project_thumbnail(&new_path, cx);
                cx.notify();

                let name = new_path.file_name().map_or_else(
                    || new_path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let title = shell.t(
                    &LocalizedMessage::new(keys::HOME_PROJECTS_RELOCATED_TITLE)
                        .with_arg("name", name)
                        .with_arg("path", new_path.display().to_string()),
                );
                let desc = shell.t(&LocalizedMessage::new(keys::HOME_PROJECTS_RELOCATED_DESC));
                let open_label =
                    shell.t(&LocalizedMessage::new(keys::HOME_PROJECTS_RELOCATED_OPEN));
                let shell_entity = cx.entity();
                let open_target = new_path.clone();

                let notif = Notification::success(desc).title(title).action(move |_, _, cx| {
                    let shell = shell_entity.clone();
                    let target = open_target.clone();
                    let n_entity = cx.entity();
                    Button::new("recent-relocated-open")
                        .outline()
                        .xsmall()
                        .label(open_label.clone())
                        .on_click(move |_, win, cx| {
                            shell.update(cx, |s, cx| {
                                s.load_workspace(&target, win, cx);
                                s.editor_workspace_mode = true;
                                cx.notify();
                            });
                            n_entity.update(cx, |toast, cx| {
                                toast.dismiss(win, cx);
                            });
                        })
                });
                window.push_notification(notif, cx);
            });
        })
        .detach();
    }

    pub(crate) fn open_missing_project_dialog(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shell_entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (title, desc, remove_lbl, cancel_lbl, locate_lbl) = {
                let s = shell_entity.read(cx);
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                (
                    s.t(&LocalizedMessage::new(keys::HOME_PROJECTS_MISSING_TITLE)
                        .with_arg("name", name)),
                    s.t(&LocalizedMessage::new(keys::HOME_PROJECTS_MISSING_DESC)
                        .with_arg("path", path.display().to_string())),
                    s.t(&LocalizedMessage::new(keys::HOME_PROJECTS_ROW_REMOVE_RECENT)),
                    s.t(&LocalizedMessage::new(keys::CONVERT_BTN_CANCEL)),
                    s.t(&LocalizedMessage::new(keys::HOME_PROJECTS_MISSING_LOCATE_BTN)),
                )
            };

            let shell_remove = shell_entity.clone();
            let path_remove = path.clone();
            let shell_locate = shell_entity.clone();
            let path_locate = path.clone();

            dialog
                .title(title)
                .w(px(460.0))
                .child(
                    div()
                        .py_1()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(desc),
                )
                .footer(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            Button::new("missing-proj-remove")
                                .ghost()
                                .small()
                                .label(remove_lbl)
                                .on_click(move |_, win, cx| {
                                    win.close_dialog(cx);
                                    shell_remove.update(cx, |s, cx| {
                                        s.remove_recent_project(&path_remove, win, cx);
                                    });
                                }),
                        )
                        .child(
                            div()
                                .h_flex()
                                .gap_2()
                                .child(
                                    Button::new("missing-proj-cancel")
                                        .ghost()
                                        .small()
                                        .label(cancel_lbl)
                                        .on_click(|_, win, cx| {
                                            win.close_dialog(cx);
                                        }),
                                )
                                .child(
                                    Button::new("missing-proj-locate")
                                        .primary()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .label(locate_lbl)
                                        .on_click(move |_, win, cx| {
                                            win.close_dialog(cx);
                                            shell_locate.update(cx, |s, cx| {
                                                s.relocate_missing_project(
                                                    path_locate.clone(),
                                                    win,
                                                    cx,
                                                );
                                            });
                                        }),
                                ),
                        ),
                )
        });
    }
}

pub(super) fn reveal_path_in_os(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}
