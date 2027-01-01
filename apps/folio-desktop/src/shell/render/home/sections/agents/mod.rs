mod installed;
mod other_ways;
mod recommended;

use super::super::super::*;
use super::render_section_header;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::gpui::ClickEvent;

impl FolioShell {
    pub(in crate::shell::render::home) fn render_home_agents(
        &self,
        max_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = self.t(&LocalizedMessage::new(keys::HOME_NAV_AGENTS));
        let options = self.collect_available_agent_options();
        let has_installed = !options.is_empty();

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
                .max_w(px(max_w))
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
                .max_w(px(max_w))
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

        let installed_list = has_installed.then(|| self.render_installed_agents_list(options, cx));
        let recommended_section = self.render_recommended_agents_section(has_installed, cx);
        let other_ways = self.render_agents_other_ways_section(cx);
        let catalog_footer = self.render_agents_catalog_footer(cx);

        div()
            .w_full()
            .max_w(px(max_w))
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

pub(super) fn render_acp_os_icons(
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
