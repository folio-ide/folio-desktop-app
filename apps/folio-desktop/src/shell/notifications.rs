//! Centralized notification, modal, and prompt-restoration flushing for Agent, ACP, and
//! Provider flows.

use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, v_flex};
use gpui_kit::gpui::{
    Context, IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div,
};

struct AcpInstallNotification;

impl FolioShell {
    pub(crate) fn flush_agent_and_provider_notifications(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flush_acp_install_notifications(window, cx);
        self.flush_pending_dialogs_and_prompts(window, cx);
        self.flush_provider_and_auth_notifications(window, cx);
        self.flush_acp_uninstall_notifications(window, cx);
    }

    fn flush_acp_install_notifications(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while let Some(agent) = self.pending_acp_progress_toasts.pop_front() {
            if !self.installing_acp_ids.contains(&agent.id) {
                continue;
            }
            let title = self.t(
                &LocalizedMessage::new(keys::AGENTS_INSTALL_IN_PROGRESS)
                    .with_arg("name", agent.name.clone()),
            );
            let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCEL));
            let id_key: SharedString = agent.id.clone().into();
            let id_bar: SharedString = format!("acp-toast-bar-{}", agent.id).into();
            let id_cancel = agent.id.clone();
            let sh = cx.entity();
            let sh_content = sh.clone();
            let ag_content = agent.clone();

            let notif = Notification::new()
                .id1::<AcpInstallNotification>(id_key)
                .with_type(NotificationType::Info)
                .autohide(false)
                .title(title)
                .content(move |_, _, cx| {
                    let shell = sh_content.read(cx);
                    let (detail, pct, indeterminate) =
                        crate::agent::views::settings_providers::acp_card::acp_install_progress_view(
                            shell,
                            &ag_content,
                        );
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            gpui_kit::component::progress::Progress::new(id_bar.clone())
                                .xsmall()
                                .loading(indeterminate)
                                .value(pct)
                                .color(cx.theme().primary),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(detail),
                        )
                        .into_any_element()
                })
                .action(move |_, _, _| {
                    let sh = sh.clone();
                    let id_c = id_cancel.clone();
                    Button::new("acp-toast-cancel")
                        .outline()
                        .small()
                        .label(cancel_lbl.clone())
                        .on_click(move |_, _, cx| {
                            sh.update(cx, |s, cx| {
                                s.cancel_acp_install(&id_c, cx);
                            });
                        })
                });
            window.push_notification(notif, cx);
        }

        while let Some((ok, agent, err_reason)) = self.pending_acp_install_toasts.pop_front() {
            let id_key: SharedString = agent.id.clone().into();
            if ok {
                let title = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_DONE_TITLE)
                        .with_arg("name", agent.name.clone()),
                );
                let desc = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_DONE_DESC)
                        .with_arg("name", agent.name.clone()),
                );
                let open_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_OPEN_BTN));
                let sh = cx.entity();
                let kind = folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                    id: agent.id.clone(),
                    name: agent.name.clone(),
                };
                let notif = Notification::success(desc)
                    .id1::<AcpInstallNotification>(id_key)
                    .title(title)
                    .action(move |_, _, cx| {
                        let sh = sh.clone();
                        let k = kind.clone();
                        let n_ent = cx.entity();
                        Button::new("acp-install-open")
                            .outline()
                            .small()
                            .label(open_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| {
                                    s.start_new_agent_thread_kind(&k, win, cx);
                                    s.home_section = crate::shell::HomeSection::Compose;
                                    cx.notify();
                                });
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    });
                window.push_notification(notif, cx);
            } else {
                let title = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_FAILED_TITLE)
                        .with_arg("name", agent.name.clone()),
                );
                let desc = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_FAILED_DESC)
                        .with_arg("name", agent.name.clone())
                        .with_arg("reason", err_reason.unwrap_or_default()),
                );
                let retry_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_RETRY));
                let sh = cx.entity();
                let ag = agent.clone();
                let notif = Notification::error(desc)
                    .id1::<AcpInstallNotification>(id_key)
                    .title(title)
                    .action(move |_, _, cx| {
                        let sh = sh.clone();
                        let ag = ag.clone();
                        let n_ent = cx.entity();
                        Button::new("acp-install-retry")
                            .outline()
                            .small()
                            .label(retry_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| {
                                    s.install_acp_registry_agent(ag.clone(), cx);
                                });
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    });
                window.push_notification(notif, cx);
            }
        }
    }

    fn flush_pending_dialogs_and_prompts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(agent) = self.pending_acp_login_dialog.take() {
            self.open_acp_login_dialog(agent, window, cx);
        }

        if let Some(model) = self.pending_local_no_tools_dialog.take() {
            self.open_local_no_tools_dialog(model, window, cx);
        }

        if let Some((saved_prompt, saved_files)) = self.pending_restore_agent_prompt.take() {
            if self.agent_prompt_input.read(cx).value().trim().is_empty() {
                self.agent_prompt_input.update(cx, |state, cx| {
                    state.set_value(saved_prompt, window, cx);
                });
            }
            for f in saved_files {
                if !self.agent_panel.attached_files.contains(&f) {
                    self.agent_panel.attached_files.push(f);
                }
            }
        }
    }

    fn flush_provider_and_auth_notifications(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while let Some((ok, title, desc)) = self.pending_provider_toasts.pop_front() {
            if ok {
                window.push_notification(Notification::success(desc).title(title), cx);
            } else {
                window.push_notification(Notification::error(desc).title(title), cx);
            }
        }

        while let Some(toast) = self.pending_acp_auth_toasts.pop_front() {
            match toast {
                crate::agent::panel::AcpAuthToast::SignedIn(name) => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_SIGNED_IN_TITLE)
                            .with_arg("name", name.clone()),
                    );
                    let desc = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_SIGNED_IN_DESC)
                            .with_arg("name", name),
                    );
                    let chat_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_START_CHATTING_BTN));
                    let sh = cx.entity();
                    let notif = Notification::success(desc)
                        .title(title)
                        .action(move |_, _, cx| {
                            let sh = sh.clone();
                            let n_ent = cx.entity();
                            Button::new("acp-auth-start-chat")
                                .outline()
                                .small()
                                .label(chat_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.agent_panel.open = true;
                                        s.home_section = crate::shell::HomeSection::Compose;
                                        cx.notify();
                                    });
                                    n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                                })
                        });
                    window.push_notification(notif, cx);
                }
                crate::agent::panel::AcpAuthToast::FailedOrCancelled { agent_name, reason } => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_FAILED_TITLE)
                            .with_arg("name", agent_name.clone()),
                    );
                    let desc = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_FAILED_DESC)
                            .with_arg("reason", reason),
                    );
                    let retry_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_RETRY_BTN));
                    let sh = cx.entity();
                    let reg_agent = self
                        .agent_panel
                        .acp_registry
                        .iter()
                        .find(|a| a.name == agent_name || a.id == agent_name)
                        .cloned();
                    let notif = Notification::warning(desc)
                        .title(title)
                        .action(move |_, _, cx| {
                            let sh = sh.clone();
                            let ag = reg_agent.clone();
                            let n_ent = cx.entity();
                            Button::new("acp-auth-retry")
                                .outline()
                                .small()
                                .label(retry_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        if let Some(agent) = ag.clone() {
                                            s.open_acp_login_dialog(agent, win, cx);
                                        } else {
                                            s.agent_panel.open = true;
                                            cx.notify();
                                        }
                                    });
                                    n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                                })
                        });
                    window.push_notification(notif, cx);
                }
                crate::agent::panel::AcpAuthToast::LoggedOut(name) => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_LOGOUT_DONE_TITLE)
                            .with_arg("name", name),
                    );
                    let desc = self.t(&LocalizedMessage::new(keys::AGENTS_LOGOUT_DONE_DESC));
                    window.push_notification(Notification::success(desc).title(title), cx);
                }
            }
        }
    }

    fn flush_acp_uninstall_notifications(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        while let Some((name, freed_bytes)) = self.pending_acp_uninstall_toasts.pop_front() {
            let title = self.t(
                &LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_TITLE)
                    .with_arg("name", name),
            );
            let desc = if freed_bytes > 0 {
                let size_str =
                    crate::agent::views::settings_providers::acp_card::format_acp_bytes(freed_bytes);
                self.t(
                    &LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_DESC_SIZE)
                        .with_arg("size", size_str),
                )
            } else {
                self.t(&LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_DESC))
            };
            window.push_notification(Notification::success(desc).title(title), cx);
        }
    }
}
