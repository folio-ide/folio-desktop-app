//! Presentation/application state for the Agent bounded context.

use crate::shell::FolioShell;
use folio_extensions::infrastructure::acp_registry::AcpRegistryAgent;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};


impl FolioShell {
    pub(crate) fn is_acp_agent_connected(&self, agent_id: &str) -> bool {
        self.agent_panel.threads.iter().any(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == agent_id)
                && t.acp_session_id.is_some()
                && self.acp_sessions.contains_key(&t.id)
        })
    }

    pub(crate) fn request_logout_acp_agent(
        &self,
        agent_id: String,
        agent_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_TITLE)
                .with_arg("name", agent_name.clone()),
        );
        let desc = self.t(
            &LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_DESC)
                .with_arg("name", agent_name),
        );
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_BTN));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_CANCEL_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let id = agent_id.clone();
            dialog
                .w(px(400.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-home-logout-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("acp-home-logout-confirm")
                                .danger()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        let matching_tids: Vec<String> = s
                                            .agent_panel
                                            .threads
                                            .iter()
                                            .filter(|t| matches!(
                                                &t.kind,
                                                folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id: tid, .. } if tid == &id
                                            ))
                                            .map(|t| t.id.clone())
                                            .collect();
                                        for tid in matching_tids {
                                            if let Some(session) = s.acp_sessions.get(&tid) {
                                                session.logout();
                                            }
                                            if let Some(thread) = s
                                                .agent_panel
                                                .threads
                                                .iter_mut()
                                                .find(|t| t.id == tid)
                                            {
                                                thread.acp_session_id = None;
                                                thread.acp_models.clear();
                                                thread.acp_current_model = None;
                                                thread.acp_config_options.clear();
                                                thread.acp_tier = None;
                                            }
                                        }
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn connect_acp_agent_from_home(
        &mut self,
        agent: AcpRegistryAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has_known_methods = self.agent_panel.threads.iter().any(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == &agent.id)
                && t.acp_auth_prompt.is_some()
        });
        if has_known_methods {
            self.open_acp_login_dialog(agent, window, cx);
            return;
        }

        let ws_root = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .unwrap_or_default();
        let existing_tid = self.agent_panel.threads.iter().find_map(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == &agent.id)
                .then(|| t.id.clone())
        });
        let tid = if let Some(tid) = existing_tid {
            tid
        } else {
            let thread = crate::agent::panel::AgentThread::with_kind(
                ws_root.clone(),
                agent.name.clone(),
                folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                    id: agent.id.clone(),
                    name: agent.name.clone(),
                },
            );
            let tid = thread.id.clone();
            self.agent_panel.threads.push(thread);
            self.agent_panel.active_thread = self.agent_panel.threads.len().saturating_sub(1);
            tid
        };
        if let Some(t) = self.agent_panel.threads.iter_mut().find(|t| t.id == tid) {
            t.acp_auth_awaiting_session = true;
        }
        self.pending_acp_connect_dialog_id = Some(agent.id.clone());
        self.ensure_acp_session_for_thread(&tid, &agent.id, &agent.name, ws_root, cx);
        cx.notify();
    }

    pub(crate) fn open_acp_login_dialog(
        &mut self,
        agent: AcpRegistryAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known_methods = self
            .agent_panel
            .threads
            .iter()
            .find_map(|t| match &t.kind {
                folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. }
                    if id == &agent.id =>
                {
                    t.acp_auth_prompt.as_ref().map(|(_, m)| m.clone())
                }
                _ => None,
            })
            .unwrap_or_default();

        let mut options: Vec<(String, String, String)> = known_methods
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    m.name.clone(),
                    m.description.clone().unwrap_or_default(),
                )
            })
            .collect();
        let term_title = self
            .t(&LocalizedMessage::new(keys::AGENTS_AUTH_TERMINAL_BTN))
            .to_string();
        let term_desc = self
            .t(
                &LocalizedMessage::new(keys::AGENTS_AUTH_TERMINAL_DESC)
                    .with_arg("name", agent.name.clone()),
            )
            .to_string();
        options.push(("__terminal__".to_owned(), term_title, term_desc));

        let initial_id = options
            .first()
            .map(|(id, _, _)| id.clone())
            .unwrap_or_else(|| "__terminal__".to_owned());
        let selected_ent: Entity<String> = cx.new(|_| initial_id);

        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_AUTH_TITLE).with_arg("name", agent.name.clone()),
        );
        let desc = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_DESC));
        let not_now_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_NOT_NOW_BTN));
        let continue_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_CONTINUE_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let ag = agent.clone();
            let sel = selected_ent.clone();
            let current_sel = selected_ent.read(cx).clone();
            let theme = cx.theme();

            let mut list = v_flex().gap_2();
            for (ix, (opt_id, opt_title, opt_desc)) in options.iter().enumerate() {
                let is_selected = current_sel == *opt_id;
                let opt_id_click = opt_id.clone();
                let sel_click = sel.clone();
                list = list.child(
                    div()
                        .id(("acp-login-opt", ix))
                        .w_full()
                        .cursor_pointer()
                        .p_3()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(if is_selected {
                            theme.primary
                        } else {
                            theme.border
                        })
                        .bg(if is_selected {
                            theme.primary.opacity(0.08)
                        } else {
                            theme.background
                        })
                        .h_flex()
                        .items_start()
                        .gap_3()
                        .on_click(move |_, _, cx| {
                            sel_click.update(cx, |s, cx| {
                                *s = opt_id_click.clone();
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .mt(px(2.0))
                                .size(px(16.0))
                                .rounded_full()
                                .border_1()
                                .border_color(if is_selected {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(is_selected.then(|| {
                                    div().size(px(8.0)).rounded_full().bg(theme.primary)
                                })),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child(opt_title.clone()),
                                )
                                .children((!opt_desc.trim().is_empty()).then(|| {
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(opt_desc.clone())
                                })),
                        ),
                );
            }

            dialog
                .w(px(460.))
                .title(title.clone())
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(desc.clone()),
                        )
                        .child(list),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-login-later")
                                .ghost()
                                .label(not_now_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child({
                            let methods_outer = known_methods.clone();
                            Button::new("acp-login-continue")
                                .primary()
                                .label(continue_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    let chosen = sel.read(cx).clone();
                                    let ag_run = ag.clone();
                                    let methods_snap = methods_outer.clone();
                                    sh.update(cx, |s, cx| {
                                        let kind = folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                                            id: ag_run.id.clone(),
                                            name: ag_run.name.clone(),
                                        };
                                        s.start_new_agent_thread_kind(&kind, win, cx);
                                        if chosen == "__terminal__" {
                                            if let Some(m) = methods_snap
                                                .iter()
                                                .find_map(|m| m.terminal_auth_command())
                                                && let Some(cmd) = m.command.or_else(|| {
                                                    folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command(&ag_run)
                                                        .map(|r| r.program.to_string_lossy().into_owned())
                                                })
                                            {
                                                let full_cmd = folio_agent::infrastructure::threads::build_cli_launch_command(
                                                    &cmd,
                                                    &m.args,
                                                    None,
                                                    None,
                                                );
                                                s.agent_panel.current_thread_mut().acp_auth_awaiting_session = true;
                                                s.launch_terminal_auth_command(&ag_run.name, full_cmd, win, cx);
                                            } else if let Some(resolved) = folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command(&ag_run) {
                                                let prog = resolved.program.to_string_lossy().into_owned();
                                                let full_cmd = folio_agent::infrastructure::threads::build_cli_launch_command(
                                                    &prog,
                                                    &["login".to_owned()],
                                                    None,
                                                    None,
                                                );
                                                s.agent_panel.current_thread_mut().acp_auth_awaiting_session = true;
                                                s.launch_terminal_auth_command(&ag_run.name, full_cmd, win, cx);
                                            }
                                        } else {
                                            let tid = s.agent_panel.current_thread().map(|t| t.id.clone()).unwrap_or_default();
                                            if let Some(session) = s.acp_sessions.get(&tid) {
                                                let t_mut = s.agent_panel.current_thread_mut();
                                                t_mut.acp_connecting = true;
                                                t_mut.acp_auth_awaiting_session = true;
                                                session.authenticate(chosen.clone());
                                            }
                                            s.home_section = crate::shell::HomeSection::Compose;
                                        }
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                })
                        })
                )
        });
    }

}
