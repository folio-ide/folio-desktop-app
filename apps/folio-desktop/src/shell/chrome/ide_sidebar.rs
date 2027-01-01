//! Document-centric IDE sidebar header, section navigation, and footer.

use std::path::Path;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::FolioShell;

pub(super) use crate::authoring::views::editor_area::IdeProjectCounts;

impl FolioShell {
    /// Renders the compact icon-only IDE sidebar using `gpui_kit::component::sidebar::Sidebar`.
    pub(crate) fn render_ide_collapsed_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let active_rel = self
            .active_doc()
            .map(|id| id.as_str().to_owned())
            .unwrap_or_default();
        let in_bib = !self.settings_open
            && !self.project_settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && self.bibliography.open;
        let in_style = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && !self.project_settings_open
            && (self.pdf_studio.open || active_rel.ends_with("style.typ"));
        let in_proj_cfg = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && (self.project_settings_open
                || active_rel == ".folio/config.toml"
                || active_rel == "doc.toml");
        let in_doc = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && !self.project_settings_open
            && self.doc_viewer.open;
        let in_assets = !self.settings_open && !self.project_settings_open && self.assets_catalog.open;
        let in_diagrams = !self.settings_open && !self.project_settings_open && self.diagrams.open;
        let in_charts = self.charts.open
            && !self.settings_open
            && !self.assets_catalog.open
            && !self.bibliography.open
            && !self.project_settings_open
            && !self.diagrams.open
            && !self.doc_viewer.open
            && !self.pdf_studio.open;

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
                    .active(in_doc)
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
                    .active(in_bib)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.open_bibliography_studio(win, cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_ASSETS)))
                    .icon(Icon::new(LucideIcon::Image))
                    .active(in_assets)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_assets_catalog(cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_DIAGRAMS)))
                    .icon(Icon::new(LucideIcon::GitFork))
                    .active(in_diagrams)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_diagrams_studio(cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_CHARTS)))
                    .icon(Icon::new(LucideIcon::ChartBar))
                    .active(in_charts)
                    .on_click(cx.listener(|this, _, win, cx| {
                        this.open_charts_studio(win, cx);
                    })),
            )
            .child(
                SidebarMenuItem::new(self.t(&LocalizedMessage::new(keys::IDE_NAV_STYLE)))
                    .icon(Icon::new(LucideIcon::Palette))
                    .active(in_style)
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
                    .active(in_proj_cfg)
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

    /// Returns the cached sidebar counts without performing any disk I/O during render.
    pub(super) fn collect_ide_project_counts(&self) -> IdeProjectCounts {
        if self.workspace.is_none() {
            IdeProjectCounts::default()
        } else {
            self.project_files.sidebar_counts
        }
    }

    /// Recomputes sidebar counts (`references.bib`, `assets/`, `diagrams/`) on a background thread.
    pub(crate) fn refresh_ide_project_counts_async(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            self.project_files.sidebar_counts = IdeProjectCounts::default();
            return;
        };
        let root = ws.root().to_path_buf();
        self.project_files.sidebar_counts_gen =
            self.project_files.sidebar_counts_gen.wrapping_add(1);
        let generation = self.project_files.sidebar_counts_gen;

        cx.spawn(async move |this, cx| {
            let counts = cx
                .background_executor()
                .spawn(async move {
                    let bib_entries = folio_authoring::workspace::read_workspace_doc_text(
                        &root,
                        Path::new("references.bib"),
                    )
                    .map_or(0, |txt| {
                        txt.lines()
                            .filter(|l| l.trim_start().starts_with('@'))
                            .count()
                    });
                    let assets =
                        crate::authoring::views::editor_area::scan_workspace_assets(&root).len();
                    let diagrams = folio_authoring::workspace::scan_diagram_bundles(&root).1.len();
                    let charts = folio_authoring::charts::scan_chart_bundles(&root).1.len();
                    IdeProjectCounts {
                        bib_entries,
                        assets,
                        diagrams,
                        charts,
                    }
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if shell.project_files.sidebar_counts_gen != generation {
                    return;
                }
                if shell.project_files.sidebar_counts != counts {
                    shell.project_files.sidebar_counts = counts;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_ide_project_header(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ws_root = self.workspace.as_ref().map(|ws| ws.root().to_path_buf());
        let project_name: SharedString = ws_root
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(
                || "Folio".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            )
            .into();
        let snap = ws_root
            .as_deref()
            .and_then(|root| self.project_snapshots.get(root));
        let subtitle: SharedString = match (
            snap.and_then(|s| s.preset.as_deref()),
            snap.and_then(|s| s.language.as_deref()),
        ) {
            (Some(p), Some(l)) => format!("{p}, {l}"),
            (Some(p), None) => p.to_owned(),
            (None, Some(l)) => l.to_owned(),
            (None, None) => "Typst · Pandoc".to_owned(),
        }
        .into();

        ListItem::new("ide-project-switcher-header")
            .rounded(cx.theme().radius)
            .px_2()
            .py_1p5()
            .on_click(cx.listener(Self::toggle_project_switcher))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .size(px(26.0))
                                    .rounded(cx.theme().radius)
                                    .bg(cx.theme().primary)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(
                                        gpui_kit::svg()
                                            .path(crate::icons::FolioIcon::BrandGlyph.asset_path())
                                            .size(px(26.0))
                                            .text_color(cx.theme().primary_foreground),
                                    ),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .v_flex()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(project_name),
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
                    .child(
                        Icon::new(LucideIcon::ChevronsUpDown)
                            .xsmall()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_ide_doc_nav(
        &self,
        counts: &IdeProjectCounts,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_rel = self
            .active_doc()
            .map(|id| id.as_str().to_owned())
            .unwrap_or_default();
        let in_bib = !self.settings_open
            && !self.project_settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && self.bibliography.open;
        let in_style = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && !self.project_settings_open
            && (self.pdf_studio.open || active_rel.ends_with("style.typ"));
        let in_proj_cfg = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && (self.project_settings_open
                || active_rel == ".folio/config.toml"
                || active_rel == "doc.toml");
        let in_doc = !self.settings_open
            && !self.assets_catalog.open
            && !self.diagrams.open
            && !self.bibliography.open
            && !self.project_settings_open
            && self.doc_viewer.open;
        let in_assets = !self.settings_open && !self.project_settings_open && self.assets_catalog.open;
        let in_diagrams = !self.settings_open && !self.project_settings_open && self.diagrams.open;

        div()
            .w_full()
            .v_flex()
            .gap_0p5()
            .child(render_ide_nav_row(
                "ide-nav-document",
                Icon::new(LucideIcon::FileText),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_DOCUMENT)),
                None,
                in_doc,
                cx.listener(|this, _, win, cx| {
                    this.settings_open = false;
                    this.sidebar_mode = super::SidebarMode::Explorer;
                    if this.doc_viewer.open {
                        cx.notify();
                    } else {
                        this.open_document_viewer(win, cx);
                    }
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-bibliography",
                Icon::new(LucideIcon::BookOpen),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_BIBLIOGRAPHY)),
                (counts.bib_entries > 0).then_some(counts.bib_entries),
                in_bib,
                cx.listener(|this, _, win, cx| {
                    this.open_bibliography_studio(win, cx);
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-assets",
                Icon::new(LucideIcon::Image),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_ASSETS)),
                (counts.assets > 0).then_some(counts.assets),
                in_assets,
                cx.listener(|this, _, _, cx| {
                    this.open_assets_catalog(cx);
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-diagrams",
                Icon::new(LucideIcon::GitFork),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_DIAGRAMS)),
                (counts.diagrams > 0).then_some(counts.diagrams),
                in_diagrams,
                cx.listener(|this, _, _, cx| {
                    this.open_diagrams_studio(cx);
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-charts",
                Icon::new(LucideIcon::ChartBar),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_CHARTS)),
                (counts.charts > 0).then_some(counts.charts),
                self.charts.open
                    && !self.settings_open
                    && !self.assets_catalog.open
                    && !self.bibliography.open
                    && !self.project_settings_open
                    && !self.diagrams.open
                    && !self.doc_viewer.open
                    && !self.pdf_studio.open,
                cx.listener(|this, _, window, cx| {
                    this.open_charts_studio(window, cx);
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-style",
                Icon::new(LucideIcon::Palette),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_STYLE)),
                None,
                in_style,
                cx.listener(|this, ev, win, cx| {
                    this.settings_open = false;
                    this.doc_viewer.open = false;
                    if this.pdf_studio.open {
                        cx.notify();
                    } else {
                        this.open_pdf_studio(ev, win, cx);
                    }
                }),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-nav-project-settings",
                Icon::new(LucideIcon::SlidersHorizontal),
                self.t(&LocalizedMessage::new(keys::IDE_NAV_PROJECT_SETTINGS)),
                None,
                in_proj_cfg,
                cx.listener(|this, _, _, cx| {
                    this.open_project_settings(cx);
                }),
                cx,
            ))
    }

    pub(super) fn render_ide_sidebar_footer(
        &self,
        diag_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .w_full()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border.opacity(0.6))
            .v_flex()
            .gap_0p5()
            .child(render_ide_toggle_row(
                "ide-footer-issues",
                Icon::new(LucideIcon::TriangleAlert),
                self.t(&LocalizedMessage::new(keys::IDE_SIDEBAR_ISSUES)),
                (diag_count > 0).then_some(diag_count),
                self.diagnostics_open,
                cx.listener(Self::toggle_diagnostics),
                cx,
            ))
            .child(render_ide_toggle_row(
                "ide-footer-agent",
                Icon::new(LucideIcon::Bot),
                self.t(&LocalizedMessage::new(keys::IDE_SIDEBAR_AGENT)),
                None,
                self.agent_panel.open,
                cx.listener(Self::toggle_agent_panel),
                cx,
            ))
            .child(render_ide_nav_row(
                "ide-footer-settings",
                Icon::new(IconName::Settings),
                self.t(&LocalizedMessage::new(keys::IDE_SIDEBAR_SETTINGS)),
                None,
                self.settings_open,
                cx.listener(Self::toggle_settings),
                cx,
            ))
    }

    pub(crate) fn open_workspace_rel_if_exists(
        &mut self,
        rel: &Path,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let exists = self
            .workspace
            .as_ref()
            .is_some_and(|ws| ws.root().join(rel).exists());
        if exists {
            self.settings_open = false;
            self.assets_catalog.open = false;
            self.diagrams.open = false;
            self.bibliography.open = false;
            self.doc_viewer.open = false;
            self.pdf_studio.open = false;
            self.open_document_path(rel, window, cx);
        }
        exists
    }
}

fn render_ide_toggle_row(
    id: &'static str,
    icon: Icon,
    label: SharedString,
    count: Option<usize>,
    active: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    ListItem::new(id)
        .rounded(cx.theme().radius)
        .px_2()
        .py_1()
        .on_click(on_click)
        .child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(
                            icon.xsmall().text_color(if active {
                                cx.theme().foreground
                            } else {
                                cx.theme().muted_foreground
                            }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .when(active, |el| el.font_weight(FontWeight::MEDIUM))
                                .text_color(if active {
                                    cx.theme().foreground
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .truncate()
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1p5()
                        .children(count.map(|n| {
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(n.to_string())
                        }))
                        .children(active.then(|| {
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(cx.theme().primary)
                        })),
                ),
        )
}

fn render_ide_nav_row(
    id: &'static str,
    icon: Icon,
    label: SharedString,
    count: Option<usize>,
    selected: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    ListItem::new(id)
        .rounded(cx.theme().radius)
        .px_2()
        .py_1()
        .selected(selected)
        .on_click(on_click)
        .child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .flex_1()
                        .child(
                            icon.xsmall().text_color(if selected {
                                cx.theme().foreground
                            } else {
                                cx.theme().muted_foreground
                            }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .when(selected, |el| el.font_weight(FontWeight::MEDIUM))
                                .text_color(if selected {
                                    cx.theme().foreground
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .truncate()
                                .child(label),
                        ),
                )
                .children(count.map(|n| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(n.to_string())
                })),
        )
}
