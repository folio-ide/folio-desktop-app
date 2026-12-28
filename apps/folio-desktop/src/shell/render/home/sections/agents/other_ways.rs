use super::super::super::super::*;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::list::ListItem;

impl FolioShell {
    pub(super) fn render_agents_other_ways_section(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
                                let local_id =
                                    folio_agent::infrastructure::provider::AgentProviderKind::Ollama
                                        .id();
                                if this.config.agent.provider == local_id
                                    && let Some(first_cloud) =
                                        folio_agent::infrastructure::provider::AgentProviderKind::ALL
                                            .iter()
                                            .find(|p| p.id() != local_id)
                                {
                                    first_cloud
                                        .id()
                                        .clone_into(&mut this.config.agent.provider);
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
    }

    pub(super) fn render_agents_catalog_footer(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let footer_text = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_COMPAT_FOOTER));
        let see_all_label = self.t(&LocalizedMessage::new(keys::AGENTS_CATALOG_SEE_ALL));

        div()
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
            )
    }
}
