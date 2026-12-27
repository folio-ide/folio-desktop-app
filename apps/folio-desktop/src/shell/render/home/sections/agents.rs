use super::super::super::*;
use super::render_section_header;
use crate::shell::HomeSection;
use crate::shell::render::home::compose;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::gpui::{Anchor, ClickEvent};

impl FolioShell {
    pub(in crate::shell::render::home) fn render_home_agents(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.t(&LocalizedMessage::new(keys::HOME_NAV_AGENTS));
        let options = self.collect_available_agent_options();
        let has_installed = !options.is_empty();
        let active_kind = self
            .agent_panel
            .current_thread()
            .map(|t| t.kind.clone());

        let action = Button::new("home-agents-settings")
            .outline()
            .small()
            .icon(IconName::Settings)
            .label(self.t(&LocalizedMessage::new(keys::HOME_NAV_SETTINGS)))
            .on_click(cx.listener(|this, _, win, cx| {
                this.settings_category = SettingsCategory::Agent;
                this.toggle_settings(&ClickEvent::default(), win, cx);
            }));

        let tabs = gpui_kit::component::tab::TabBar::new("home-agents-top-tabs")
            .underline()
            .selected_index(self.home_agents_tab.min(1))
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                this.home_agents_tab = *idx;
                cx.notify();
            }))
            .child(
                gpui_kit::component::tab::Tab::new()
                    .label(self.t(&LocalizedMessage::new(keys::PROVIDERS_TAB_AGENTS))),
            )
            .child(
                gpui_kit::component::tab::Tab::new()
                    .label(self.t(&LocalizedMessage::new(keys::PROVIDERS_TAB_MODELS_KEYS))),
            );

        if self.home_agents_tab == 1 {
            return div()
                .w_full()
                .max_w(px(840.0))
                .h_full()
                .min_h_0()
                .v_flex()
                .gap_4()
                .child(render_section_header(title, action, cx))
                .child(tabs)
                .child(
                    div()
                        .id("home-models-keys-scroll")
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_4()
                        .child(self.render_llm_providers_settings(cx)),
                )
                .into_any_element();
        }

        if self.home_agents_show_all {
            let back_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_BACK));
            let catalog_title = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_TITLE));
            return div()
                .w_full()
                .max_w(px(840.0))
                .h_full()
                .min_h_0()
                .v_flex()
                .gap_4()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    Button::new("home-agents-back")
                                        .outline()
                                        .small()
                                        .icon(LucideIcon::ArrowLeft)
                                        .label(back_lbl)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.home_agents_show_all = false;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(catalog_title),
                                ),
                        )
                        .child(action),
                )
                .child(
                    div()
                        .id("home-agents-all-scroll")
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_4()
                        .child(self.render_acp_registry_settings(cx)),
                )
                .into_any_element();
        }

        let installed_list = has_installed.then(|| {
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
                            .find(|a| &a.id == id)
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
                        .map(|a| crate::agent::views::settings_providers::acp_card::acp_install_progress_view(self, a));

                    let acp_actions = reg_agent.as_ref().map(|agent| {
                        let is_installing = self.installing_acp_ids.contains(&agent.id);
                        let installed_ver = self.agent_panel.installed_acp_versions.get(&agent.id);
                        let update_available = installed_ver
                            .is_some_and(|v| v != &agent.version)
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
        });

        let recommended_targets = ["antigravity", "claude", "codex", "opencode"];
        let mut recommended_agents: Vec<_> = recommended_targets
            .iter()
            .filter_map(|needle| {
                self.agent_panel.acp_registry.iter().find(|agent| {
                    let id_low = agent.id.to_lowercase();
                    let name_low = agent.name.to_lowercase();
                    (id_low.contains(needle) || name_low.contains(needle))
                        && !self.agent_panel.installed_acp_ids.contains(&agent.id)
                })
            })
            .collect();
        recommended_agents.dedup_by(|a, b| a.id == b.id);

        let recommended_section = (!recommended_agents.is_empty()).then(|| {
            let rec_title = self.t(&LocalizedMessage::new(keys::AGENTS_RECOMMENDED_TITLE));
            let rec_subtitle = (!has_installed)
                .then(|| self.t(&LocalizedMessage::new(keys::AGENTS_RECOMMENDED_SUBTITLE)));
            let install_label = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_BTN));

            let rows = recommended_agents.into_iter().enumerate().map(|(ix, agent)| {
                let is_installing = self.installing_acp_ids.contains(&agent.id);
                let install_progress = is_installing.then(|| {
                    crate::agent::views::settings_providers::acp_card::acp_install_progress_view(
                        self, agent,
                    )
                });
                let req = folio_extensions::infrastructure::acp_registry::inspect_acp_install_requirements(agent);
                let req_text = match req.extra_program {
                    Some(program) => self.t(
                        &LocalizedMessage::new(keys::AGENTS_INSTALL_NEEDS_EXTRA)
                            .with_arg("program", program),
                    ),
                    None => self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_NO_EXTRA)),
                };
                let mut parts: Vec<String> = Vec::new();
                if let Some(author) = agent.authors.first().filter(|s| !s.trim().is_empty()) {
                    parts.push(
                        self.t(
                            &LocalizedMessage::new(keys::AGENTS_BY_AUTHOR)
                                .with_arg("author", author.trim().to_owned()),
                        )
                        .to_string(),
                    );
                }
                parts.push(req_text.to_string());
                if !agent.description.trim().is_empty() {
                    parts.push(agent.description.trim().to_owned());
                }
                let subtitle: SharedString = parts.join(" · ").into();
                let agent_owned = agent.clone();

                div()
                    .w_full()
                    .py_3()
                    .px_3p5()
                    .when(ix > 0, |d| d.border_t_1().border_color(cx.theme().border))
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
                                    .h_flex()
                                    .items_center()
                                    .gap_3()
                                    .flex_1()
                                    .min_w_0()
                                    .child(crate::icons::acp_agent_icon_element(&agent.id, 18.0, cx))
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
                                                            .child(agent.name.clone()),
                                                    )
                                                    .when(!agent.version.trim().is_empty(), |d| {
                                                        d.child(
                                                            div()
                                                                .text_size(px(10.0))
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(format!("v{}", agent.version.trim())),
                                                        )
                                                    })
                                                    .child(render_acp_os_icons(agent, cx)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(subtitle),
                                            ),
                                    ),
                            )
                            .child(if let Some((prog, _, _)) = install_progress.as_ref() {
                                let cancel_lbl =
                                    self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCEL));
                                let id_cancel = agent.id.clone();
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(crate::agent::views::settings_providers::acp_card::render_acp_installing_indicator(
                                        ("home-rec-circle", ix),
                                        ("home-rec-marker", ix),
                                        prog.clone(),
                                        cx,
                                    ))
                                    .child(
                                        Button::new(("home-rec-cancel", ix))
                                            .outline()
                                            .small()
                                            .label(cancel_lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cancel_acp_install(&id_cancel, cx);
                                            })),
                                    )
                                    .into_any_element()
                            } else {
                                Button::new(("home-rec-install", ix))
                                    .outline()
                                    .small()
                                    .label(install_label.clone())
                                    .on_click(cx.listener(move |this, _, win, cx| {
                                        this.request_install_acp_agent(agent_owned.clone(), win, cx);
                                    }))
                                    .into_any_element()
                            }),
                    )
                    .when_some(install_progress, |d, (_, pct, indeterminate)| {
                        d.child(
                            crate::agent::views::settings_providers::acp_card::render_acp_installing_progress(
                                ("home-rec-progress", ix),
                                pct,
                                indeterminate,
                                cx,
                            ),
                        )
                    })
            });

            div()
                .w_full()
                .v_flex()
                .gap_2()
                .child(
                    div()
                        .v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(rec_title),
                        )
                        .when_some(rec_subtitle, |d, sub| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(sub),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .rounded(cx.theme().radius_lg)
                        .border_1()
                        .border_color(cx.theme().border)
                        .overflow_hidden()
                        .v_flex()
                        .children(rows),
                )
        });

        let other_ways = {
            let other_title = self.t(&LocalizedMessage::new(keys::AGENTS_OTHER_WAYS_TITLE));
            let api_title = self.t(&LocalizedMessage::new(keys::AGENTS_OTHER_API_TITLE));
            let api_desc = self.t(&LocalizedMessage::new(keys::AGENTS_OTHER_API_DESC));
            let local_title = self.t(&LocalizedMessage::new(keys::AGENTS_OTHER_LOCAL_TITLE));
            let local_desc = self.t(&LocalizedMessage::new(keys::AGENTS_OTHER_LOCAL_DESC));

            div()
                .w_full()
                .v_flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(other_title),
                )
                .child(
                    div()
                        .w_full()
                        .rounded(cx.theme().radius_lg)
                        .border_1()
                        .border_color(cx.theme().border)
                        .overflow_hidden()
                        .v_flex()
                        .child(
                            ListItem::new("home-other-api")
                                .py_3()
                                .px_3p5()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.home_agents_tab = 1;
                                    let local_id = folio_agent::infrastructure::provider::AgentProviderKind::Ollama.id();
                                    if this.config.agent.provider == local_id
                                        && let Some(first_cloud) = folio_agent::infrastructure::provider::AgentProviderKind::ALL
                                            .iter()
                                            .find(|p| p.id() != local_id)
                                    {
                                        first_cloud.id().clone_into(&mut this.config.agent.provider);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w_full()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    Icon::new(LucideIcon::KeyRound)
                                                        .small()
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .v_flex()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(cx.theme().foreground)
                                                                .child(api_title),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(api_desc),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            Icon::new(LucideIcon::ChevronRight)
                                                .small()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                ),
                        )
                        .child(
                            ListItem::new("home-other-local")
                                .py_3()
                                .px_3p5()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.home_agents_tab = 1;
                                    folio_agent::infrastructure::provider::AgentProviderKind::Ollama
                                        .id()
                                        .clone_into(&mut this.config.agent.provider);
                                    this.refresh_agent_discovered_models(cx);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w_full()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    Icon::new(LucideIcon::Monitor)
                                                        .small()
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .v_flex()
                                                        .gap_0p5()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(cx.theme().foreground)
                                                                .child(local_title),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(local_desc),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            Icon::new(LucideIcon::ChevronRight)
                                                .small()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                ),
                        ),
                )
        };

        let footer_text = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_COMPAT_FOOTER));
        let see_all_label = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_SEE_ALL));

        let catalog_footer = div()
            .w_full()
            .h_flex()
            .items_center()
            .gap_2()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(footer_text)
            .child(
                Button::new("home-agents-toggle-all")
                    .link()
                    .small()
                    .label(see_all_label)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_agents_show_all = true;
                        cx.notify();
                    })),
            );

        div()
            .w_full()
            .max_w(px(840.0))
            .h_full()
            .min_h_0()
            .v_flex()
            .gap_4()
            .child(render_section_header(title, action, cx))
            .child(tabs)
            .child(
                div()
                    .id("home-agents-scroll")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .v_flex()
                    .gap_6()
                    .when_some(installed_list, |d, list| d.child(list))
                    .when_some(recommended_section, |d, rec| d.child(rec))
                    .child(other_ways)
                    .child(catalog_footer),
            )
            .into_any_element()
    }
}

fn render_acp_os_icons(
    agent: &folio_extensions::infrastructure::acp_registry::AcpRegistryAgent,
    cx: &App,
) -> impl IntoElement {
    let support = agent.platform_support();
    div()
        .h_flex()
        .items_center()
        .gap_1()
        .when(support.linux, |d| {
            d.child(
                Icon::new(crate::icons::FolioIcon::Linux)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
        })
        .when(support.macos, |d| {
            d.child(
                Icon::new(crate::icons::FolioIcon::MacOs)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
        })
        .when(support.windows, |d| {
            d.child(
                Icon::new(crate::icons::FolioIcon::Windows)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            )
        })
}

