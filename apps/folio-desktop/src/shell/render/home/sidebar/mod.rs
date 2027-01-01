mod history;

use super::super::super::*;
use crate::shell::HomeSection;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::Icon;
use gpui_kit::component::badge::Badge;
use gpui_kit::component::list::ListItem;
use gpui_kit::gpui::ClickEvent;

impl FolioShell {
    pub(super) fn render_home_sidebar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let nav_home = self.t(&LocalizedMessage::new(keys::HOME_NAV_HOME));
        let nav_projects = self.t(&LocalizedMessage::new(keys::HOME_NAV_PROJECTS));
        let nav_styles = self.t(&LocalizedMessage::new(keys::HOME_NAV_STYLES));
        let nav_agents = self.t(&LocalizedMessage::new(keys::HOME_NAV_AGENTS));

        let header = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .px_2()
            .pt_1()
            .child(
                Button::new("home-brand-reset")
                    .ghost()
                    .small()
                    .child(
                        gpui_kit::svg()
                            .path(crate::icons::FolioIcon::BrandWordmarkFinal.asset_path())
                            .h(px(19.0))
                            .w(px(19.0 * super::logo_animation::LOGO_ASPECT_RATIO))
                            .text_color(cx.theme().primary),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_section = HomeSection::Compose;
                        this.home_agent_picker_open = false;
                        this.agent_panel.model_picker_open = false;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("home-command-palette")
                    .ghost()
                    .xsmall()
                    .label("Ctrl+K")
                    .tooltip("Command Palette")
                    .on_click(cx.listener(Self::open_palette)),
            );

        let new_conv_btn = Self::render_home_new_conversation_btn(cx);

        let nav_items = div()
            .v_flex()
            .gap_1()
            .child(self.render_home_nav_item(
                "home-nav-home",
                gpui_kit::assets::IconName::House,
                nav_home,
                HomeSection::Compose,
                cx,
            ))
            .child(self.render_home_nav_item(
                "home-nav-projects",
                IconName::FolderOpen,
                nav_projects,
                HomeSection::Projects,
                cx,
            ))
            .child(self.render_home_nav_item(
                "home-nav-styles",
                IconName::Copy,
                nav_styles,
                HomeSection::Styles,
                cx,
            ))
            .child(self.render_home_nav_item(
                "home-nav-agents",
                IconName::Settings,
                nav_agents,
                HomeSection::Agents,
                cx,
            ));

        let chat_history = self.render_home_chat_history(window, cx);
        let footer = self.render_home_sidebar_footer(cx);

        div()
            .w(px(236.0))
            .h_full()
            .flex_shrink_0()
            .bg(cx.theme().sidebar)
            .p_3()
            .v_flex()
            .gap_3()
            .child(header)
            .child(nav_items)
            .child(div().h(px(1.0)).w_full().bg(cx.theme().border.opacity(0.6)))
            .child(new_conv_btn)
            .child(chat_history)
            .child(footer)
    }

    fn render_home_sidebar_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let nav_whats_new = self.t(&LocalizedMessage::new(keys::HOME_NAV_WHATS_NEW));
        let nav_settings = self.t(&LocalizedMessage::new(keys::HOME_NAV_SETTINGS));

        div()
            .v_flex()
            .gap_1()
            .child(
                ListItem::new("home-nav-whats-new")
                    .rounded(cx.theme().radius)
                    .selected(self.home_whats_new_open)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.home_whats_new_open = !this.home_whats_new_open;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(Icon::new(IconName::ArrowUp).small())
                                    .child(nav_whats_new),
                            )
                            .child(Badge::new().count(1)),
                    ),
            )
            .child(
                ListItem::new("home-nav-settings")
                    .rounded(cx.theme().radius)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.toggle_settings(&ClickEvent::default(), win, cx);
                    }))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(Icon::new(IconName::Settings).small())
                            .child(nav_settings),
                    ),
            )
    }

    fn render_home_nav_item(
        &self,
        id: &'static str,
        icon: impl Into<Icon>,
        label: SharedString,
        target: HomeSection,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_selected = match target {
            HomeSection::Compose => {
                self.home_section == HomeSection::Compose
                    || self.home_section == HomeSection::DocumentProposal
            }
            HomeSection::Projects => {
                self.home_section == HomeSection::Projects
                    || self.home_section == HomeSection::NewProject
                    || self.home_section == HomeSection::ConvertFolder
            }
            _ => self.home_section == target,
        };
        ListItem::new(id)
            .rounded(cx.theme().radius)
            .selected(is_selected)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.home_section = target;
                this.home_agent_picker_open = false;
                this.agent_panel.model_picker_open = false;
                if target == HomeSection::Projects {
                    this.ensure_latest_project_thumbnail(cx);
                }
                cx.notify();
            }))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(Icon::new(icon).small())
                    .child(label),
            )
    }

    pub(super) fn render_home_whats_new_overlay(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let progress = crate::shell::render::home::motion::presence_progress(
            "home-whats-new-presence",
            self.home_whats_new_open,
            window,
            cx,
        )?;
        let heading = format!(
            "{} · v{}",
            self.t(&LocalizedMessage::new(keys::HOME_NAV_WHATS_NEW)),
            env!("CARGO_PKG_VERSION")
        );
        Some(
            div()
                .id("home-whats-new-overlay")
                .absolute()
                .inset_0()
                .opacity(progress)
                .bg(cx.theme().background.opacity(0.72))
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.home_whats_new_open = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("home-whats-new-card")
                        .w(px(460.0))
                        .max_w_full()
                        .mt(px((1.0 - progress) * 8.0))
                        .v_flex()
                        .gap_3()
                        .p_5()
                        .rounded(cx.theme().radius_lg)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .shadow_lg()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(heading),
                                )
                                .child(
                                    Button::new("home-whats-new-close")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Close)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.home_whats_new_open = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Agent-first start screen, Typst + Pandoc workflow, Style Packs, Fontsource directory, and full Linux/macOS/Windows support."),
                        ),
                ),
        )
    }
}
