use super::super::super::super::*;
use super::render_acp_os_icons;
use folio_settings::i18n::locales::keys;

impl FolioShell {
    pub(super) fn render_recommended_agents_section(
        &self,
        has_installed: bool,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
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
        if recommended_agents.is_empty() {
            return None;
        }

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

        Some(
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
                ),
        )
    }
}
