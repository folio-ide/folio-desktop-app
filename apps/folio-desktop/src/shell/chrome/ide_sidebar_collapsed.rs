//! Compact icon-only IDE sidebar rendered via `gpui_kit::component::sidebar::Sidebar`.

use folio_settings::config::DockSide;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::FolioShell;

impl FolioShell {
    /// Renders the compact icon-only IDE sidebar using `gpui_kit::component::sidebar::Sidebar`.
    pub(crate) fn render_ide_collapsed_sidebar(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let nav = self.ide_nav_state();

        let header = SidebarHeader::new().child(
            div()
                .id("ide-collapsed-brand-expand")
                .size(px(26.0))
                .rounded(cx.theme().radius)
                .bg(cx.theme().primary)
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sidebar_open = true;
                    cx.notify();
                }))
                .child(
                    gpui_kit::svg()
                        .path(crate::icons::FolioIcon::BrandGlyph.asset_path())
                        .size(px(26.0))
                        .text_color(cx.theme().primary_foreground),
                ),
        );

        let nav_menu = SidebarMenu::new()
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_DOCUMENT)))
                    .icon(Icon::new(LucideIcon::FileText))
                    .active(nav.in_doc)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.settings_open = false;
                        this.sidebar_mode = super::SidebarMode::Explorer;
                        if this.doc_viewer.open {
                            cx.notify();
                        } else {
                            this.open_document_viewer(win, cx);
                        }
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_BIBLIOGRAPHY)))
                    .icon(Icon::new(LucideIcon::BookOpen))
                    .active(nav.in_bib)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.open_bibliography_studio(win, cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_ASSETS)))
                    .icon(Icon::new(LucideIcon::Image))
                    .active(nav.in_assets)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_assets_catalog(cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_DIAGRAMS)))
                    .icon(Icon::new(LucideIcon::GitFork))
                    .active(nav.in_diagrams)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_diagrams_studio(cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_CHARTS)))
                    .icon(Icon::new(LucideIcon::ChartBar))
                    .active(nav.in_charts)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.open_charts_studio(win, cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_STYLE)))
                    .icon(Icon::new(LucideIcon::Palette))
                    .active(nav.in_style)
                    .on_click(cx.listener(|this, ev, win, cx| {
                        this.settings_open = false;
                        this.doc_viewer.open = false;
                        if this.pdf_studio.open {
                            cx.notify();
                        } else {
                            this.open_pdf_studio(ev, win, cx);
                        }
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::GIT_TITLE)))
                    .icon(Icon::new(LucideIcon::GitBranch))
                    .active(nav.in_git)
                    .on_click(cx.listener(|this, ev, win, cx| {
                        this.sidebar_mode = super::SidebarMode::Explorer;
                        this.toggle_git_view(ev, win, cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_PROJECT_SETTINGS)))
                    .icon(Icon::new(LucideIcon::SlidersHorizontal))
                    .active(nav.in_proj_cfg)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_project_settings(cx);
                    })),
            );

        let footer_menu = SidebarMenu::new()
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::HOME_NAV_HOME)))
                    .icon(Icon::new(LucideIcon::House))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.return_to_home(cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_SIDEBAR_ISSUES)))
                    .icon(Icon::new(LucideIcon::TriangleAlert))
                    .active(self.diagnostics_open)
                    .on_click(cx.listener(Self::toggle_diagnostics)),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_SIDEBAR_AGENT)))
                    .icon(Icon::new(LucideIcon::Bot))
                    .active(self.agent_panel.open)
                    .on_click(cx.listener(Self::toggle_agent_panel)),
            )
            .child(
                SidebarMenuItem::new("Expand")
                    .icon(Icon::new(LucideIcon::PanelLeftOpen))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar_open = true;
                        cx.notify();
                    })),
            );

        Sidebar::new("ide-sidebar-collapsed")
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(true)
            .header(header)
            .child(nav_menu)
            .child(footer_menu)
    }

    /// Wraps the workspace body with the IDE sidebar, animating smoothly between
    /// the compact `48 px` icon rail and the full `240 px` resizable panel.
    pub(crate) fn render_workspace_with_sidebar_motion(
        &self,
        center_and_agent: AnyElement,
        sidebar_side: DockSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let motion = cx.theme().motion_tokens().clone();
        let sb_sample = Presence::new("ide-sidebar-motion", self.sidebar_open)
            .transition(Transition::new(motion.duration_fast).easing(motion.easing_move))
            .sample(window, cx);
        let sb_progress = sb_sample.progress.clamp(0.0, 1.0);
        let sb_animating = sb_sample.progress > 0.001 && sb_sample.progress < 0.999;

        if sb_animating {
            let anim_w = 48.0 + (240.0 - 48.0) * sb_progress;
            let sb_body = if sb_progress >= 0.45 {
                self.render_sidebar(cx).into_any_element()
            } else {
                self.render_ide_collapsed_sidebar(cx).into_any_element()
            };
            let sb_el = div()
                .w(px(anim_w))
                .flex_shrink_0()
                .h_full()
                .overflow_hidden()
                .child(sb_body);
            let main = div().flex_1().min_w_0().h_full().child(center_and_agent);
            return match sidebar_side {
                DockSide::Left => div()
                    .size_full()
                    .h_flex()
                    .overflow_hidden()
                    .child(sb_el)
                    .child(main)
                    .into_any_element(),
                DockSide::Right => div()
                    .size_full()
                    .h_flex()
                    .overflow_hidden()
                    .child(main)
                    .child(sb_el)
                    .into_any_element(),
            };
        }

        if self.sidebar_open {
            let sidebar_res = resizable_panel()
                .size(px(240.0))
                .size_range(px(180.0)..px(420.0))
                .child(self.render_sidebar(cx));
            let main_res = resizable_panel().child(center_and_agent);
            return match sidebar_side {
                DockSide::Left => h_resizable("shell-workspace-split")
                    .child(sidebar_res)
                    .child(main_res)
                    .into_any_element(),
                DockSide::Right => h_resizable("shell-workspace-split")
                    .child(main_res)
                    .child(sidebar_res)
                    .into_any_element(),
            };
        }

        let collapsed = self.render_ide_collapsed_sidebar(cx);
        let main = div().flex_1().min_w_0().h_full().child(center_and_agent);
        match sidebar_side {
            DockSide::Left => div()
                .size_full()
                .h_flex()
                .overflow_hidden()
                .child(collapsed)
                .child(main)
                .into_any_element(),
            DockSide::Right => div()
                .size_full()
                .h_flex()
                .overflow_hidden()
                .child(main)
                .child(collapsed)
                .into_any_element(),
        }
    }
}
