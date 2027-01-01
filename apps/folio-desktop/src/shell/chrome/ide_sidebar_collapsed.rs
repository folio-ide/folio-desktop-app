//! Compact icon-only IDE sidebar rendered via `gpui_kit::component::sidebar::Sidebar`.

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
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
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_PROJECT_SETTINGS)))
                    .icon(Icon::new(LucideIcon::SlidersHorizontal))
                    .active(nav.in_proj_cfg)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_project_settings(cx);
                    })),
            );

        let footer_menu = SidebarMenu::new()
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
}
