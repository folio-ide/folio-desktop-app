use super::super::super::super::*;
use super::render_acp_os_icons;
use crate::shell::HomeSection;
use crate::shell::render::home::{HomeAgentOption, compose};
use folio_agent::infrastructure::threads::ThreadKind;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::gpui::Anchor;

impl FolioShell {
    pub(super) fn render_installed_agents_list(
        &self,
        options: Vec<HomeAgentOption>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_kind = self
            .agent_panel
            .current_thread()
            .map(|t| t.kind.clone());
        let update_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_UPDATE_BTN));
        let uninstall_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_UNINSTALL_BTN));
        let connect_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_CONNECT_BTN));
        let connected_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_CONNECTED_BADGE));
        let switch_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_SWITCH_ACCOUNT));
        let logout_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_BTN));
        let shell_entity = cx.entity();

        div()
            .w_full()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .v_flex()
            .children(options.into_iter().enumerate().map(|(ix, opt)| {
                let active = active_kind.as_ref() == Some(&opt.kind);
                let kind = opt.kind.clone();
                let kind_click = opt.kind.clone();

                let reg_agent = match &kind {
                    ThreadKind::AcpAgent { id, .. } => self
                        .agent_panel
                        .acp_registry
                        .iter()
                        .find(|a| a.id == *id)
                        .cloned(),
                    _ => None,
                };

                let mut subtitle_parts = vec![opt.badge.to_owned()];
                if let Some(agent) = reg_agent.as_ref() {
                    if let Some(author) = agent.authors.first().filter(|s| !s.trim().is_empty()) {
                        subtitle_parts.push(
                            self.t(
                                &LocalizedMessage::new(keys::AGENTS_BY_AUTHOR)
                                    .with_arg("author", author.trim().to_owned()),
                            )
                            .to_string(),
                        );
                    }
                    if !agent.version.trim().is_empty() {
                        subtitle_parts.push(format!("v{}", agent.version.trim()));
                    }
                }

                let install_progress = reg_agent
                    .as_ref()
                    .filter(|a| self.installing_acp_ids.contains(&a.id))
                    .map(|a| {
                        crate::agent::views::settings_providers::acp_card::acp_install_progress_view(
                            self, a,
                        )
                    });

                let acp_actions = reg_agent.as_ref().map(|agent| {
                    let is_installing = self.installing_acp_ids.contains(&agent.id);
                    let installed_ver = self.agent_panel.installed_acp_versions.get(&agent.id);
                    let update_available = installed_ver.is_some_and(|v| v != &agent.version)
                        && !agent.version.trim().is_empty();

                    if is_installing {
                        let prog = install_progress
                            .as_ref()
                            .map(|(lbl, _, _)| lbl.clone())
                            .unwrap_or_default();
                        let cancel_lbl =
                            self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCEL));
                        let id_cancel = agent.id.clone();
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(crate::agent::views::settings_providers::acp_card::render_acp_installing_indicator(
                                ("home-inst-circle", ix),
                                ("home-inst-marker", ix),
                                prog,
                                cx,
                            ))
                            .child(
                                Button::new(("home-inst-cancel", ix))
                                    .outline()
                                    .xsmall()
                                    .label(cancel_lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.cancel_acp_install(&id_cancel, cx);
                                    })),
                            )
                            .into_any_element()
                    } else {
                        let is_connected = self.is_acp_agent_connected(&agent.id);
                        let agent_up = agent.clone();
                        let agent_connect = agent.clone();
                        let agent_switch = agent.clone();
                        let id_logout = agent.id.clone();
                        let name_logout = agent.name.clone();
                        let id_remove = agent.id.clone();
                        let name_remove = agent.name.clone();
                        let sh_menu = shell_entity.clone();
                        let sw_lbl = switch_lbl.clone();
                        let lo_lbl = logout_lbl.clone();
                        let un_lbl = uninstall_lbl.clone();

                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .when_some(update_available.then_some(agent_up), |d, agent_up| {
                                d.child(
                                    Button::new(("home-installed-update", ix))
                                        .outline()
                                        .xsmall()
                                        .label(update_lbl.clone())
                                        .on_click(cx.listener(move |this, _, win, cx| {
                                            this.request_install_acp_agent(
                                                agent_up.clone(),
                                                win,
                                                cx,
                                            );
                                        })),
                                )
                            })
                            .child(if is_connected {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(cx.theme().radius)
                                    .bg(cx.theme().success.opacity(0.14))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().success)
                                    .child(connected_lbl.clone())
                                    .into_any_element()
                            } else {
                                let is_connecting = self
                                    .pending_acp_connect_dialog_id
                                    .as_deref()
                                    == Some(agent.id.as_str());
                                Button::new(("home-installed-connect", ix))
                                    .outline()
                                    .xsmall()
                                    .loading(is_connecting)
                                    .label(connect_lbl.clone())
                                    .on_click(cx.listener(move |this, _, win, cx| {
                                        this.connect_acp_agent_from_home(
                                            agent_connect.clone(),
                                            win,
                                            cx,
                                        );
                                    }))
                                    .into_any_element()
                            })
                            .child(
                                Button::new(("home-installed-menu", ix))
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::Ellipsis)
                                    .dropdown_menu_with_anchor(
                                        Anchor::TopRight,
                                        move |menu, _, _| {
                                            let sh1 = sh_menu.clone();
                                            let sh2 = sh_menu.clone();
                                            let sh3 = sh_menu.clone();
                                            let ag_sw = agent_switch.clone();
                                            let id_lo = id_logout.clone();
                                            let nm_lo = name_logout.clone();
                                            let id_rm = id_remove.clone();
                                            let nm_rm = name_remove.clone();
                                            let mut m = menu.item(
                                                PopupMenuItem::new(sw_lbl.clone())
                                                    .icon(LucideIcon::UserRound)
                                                    .on_click(move |_, win, cx| {
                                                        sh1.update(cx, |s, cx| {
                                                            s.open_acp_login_dialog(
                                                                ag_sw.clone(),
                                                                win,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            );
                                            if is_connected {
                                                m = m.item(
                                                    PopupMenuItem::new(lo_lbl.clone())
                                                        .icon(LucideIcon::LogOut)
                                                        .on_click(move |_, win, cx| {
                                                            sh2.update(cx, |s, cx| {
                                                                s.request_logout_acp_agent(
                                                                    id_lo.clone(),
                                                                    nm_lo.clone(),
                                                                    win,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                );
                                            }
                                            m.separator().item(
                                                PopupMenuItem::new(un_lbl.clone())
                                                    .icon(LucideIcon::Trash)
                                                    .on_click(move |_, win, cx| {
                                                        sh3.update(cx, |s, cx| {
                                                            s.request_uninstall_acp_agent(
                                                                id_rm.clone(),
                                                                nm_rm.clone(),
                                                                win,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                        },
                                    ),
                            )
                            .into_any_element()
                    }
                });

                div()
                    .w_full()
                    .py_2p5()
                    .px_3()
                    .when(ix > 0, |d| d.border_t_1().border_color(cx.theme().border))
                    .when(active, |d| d.bg(cx.theme().accent.opacity(0.45)))
                    .v_flex()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .id(("home-agent-open", ix))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .h_flex()
                                    .items_center()
                                    .gap_3()
                                    .on_click(cx.listener(move |this, _, win, cx| {
                                        this.start_new_agent_thread_kind(&kind_click, win, cx);
                                        this.home_section = HomeSection::Compose;
                                        cx.notify();
                                    }))
                                    .child(compose::render_agent_kind_icon(&kind, 18.0, cx))
                                    .child(
                                        div()
                                            .v_flex()
                                            .gap_0p5()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(cx.theme().foreground)
                                                            .truncate()
                                                            .child(opt.label),
                                                    )
                                                    .when_some(reg_agent.as_ref(), |d, a| {
                                                        d.child(render_acp_os_icons(a, cx))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(subtitle_parts.join(" · ")),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .when_some(acp_actions, |d, actions| d.child(actions))
                                    .when(active, |d| {
                                        d.child(
                                            Icon::new(IconName::Check)
                                                .xsmall()
                                                .text_color(cx.theme().primary),
                                        )
                                    }),
                            ),
                    )
                    .when_some(install_progress, |d, (_, pct, indeterminate)| {
                        d.child(
                            crate::agent::views::settings_providers::acp_card::render_acp_installing_progress(
                                ("home-inst-progress", ix),
                                pct,
                                indeterminate,
                                cx,
                            ),
                        )
                    })
            }))
    }
}
