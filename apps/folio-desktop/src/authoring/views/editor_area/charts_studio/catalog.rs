use super::native_chart::render_native_gpui_chart;
use super::{ChartCatalogPreset, ChartsViewMode};
use crate::shell::FolioShell;
use folio_authoring::charts::{ChartKind, ChartSpec, ChartThemePreset, scan_chart_bundles};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

pub(super) fn catalog_presets() -> Vec<ChartCatalogPreset> {
    vec![
        ChartCatalogPreset {
            id: "bar",
            title: "Bar Chart",
            subtitle: "Grouped vertical bars for comparing categories",
            kind: ChartKind::Bar,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "bar-stacked",
            title: "Stacked Bar",
            subtitle: "Stacked vertical bars showing part-to-whole totals",
            kind: ChartKind::Bar,
            stacked: true,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "bar-horizontal",
            title: "Horizontal Bar",
            subtitle: "Horizontal bars ideal for ranked or long labels",
            kind: ChartKind::Bar,
            stacked: false,
            horizontal: true,
            donut: false,
        },
        ChartCatalogPreset {
            id: "line",
            title: "Line Chart",
            subtitle: "Continuous trends and multi-series comparisons",
            kind: ChartKind::Line,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "area",
            title: "Area Chart",
            subtitle: "Filled curves highlighting volume over time",
            kind: ChartKind::Area,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "area-stacked",
            title: "Stacked Area",
            subtitle: "Layered cumulative areas across multiple series",
            kind: ChartKind::Area,
            stacked: true,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "pie",
            title: "Pie Chart",
            subtitle: "Circular proportions across categories",
            kind: ChartKind::Pie,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "donut",
            title: "Donut Chart",
            subtitle: "Ring chart with clean central cutout",
            kind: ChartKind::Pie,
            stacked: false,
            horizontal: false,
            donut: true,
        },
        ChartCatalogPreset {
            id: "arc-gauge",
            title: "Arc / Gauge",
            subtitle: "Concentric radial progress and gauge arcs",
            kind: ChartKind::ArcGauge,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "radar",
            title: "Radar Chart",
            subtitle: "Multi-axis spider comparison across metrics",
            kind: ChartKind::Radar,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "radial-line",
            title: "Radial Line",
            subtitle: "Polar radial polygon with concentric rings",
            kind: ChartKind::RadialLine,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "candlestick",
            title: "Candlestick",
            subtitle: "OHLC financial / range intervals",
            kind: ChartKind::Candlestick,
            stacked: false,
            horizontal: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "sankey",
            title: "Sankey Flow",
            subtitle: "Weighted flow paths between stages",
            kind: ChartKind::Sankey,
            stacked: false,
            horizontal: false,
            donut: false,
        },
    ]
}

impl FolioShell {
    pub(super) fn ensure_chart_catalog_thumbs(&mut self) {
        if !self.charts.catalog_thumbs.is_empty() {
            return;
        }
        self.charts.catalog_thumbs = catalog_presets()
            .into_iter()
            .map(|p| (p, std::path::PathBuf::new()))
            .collect();
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_charts_catalog_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let saved_entries = self
            .workspace
            .as_ref()
            .map_or(Vec::new(), |ws| scan_chart_bundles(ws.root()).1);
        let avail_w = (window.viewport_size().width.as_f32() - 320.0).max(340.0);
        let cols = (avail_w / 360.0).floor().clamp(1.0, 3.0) as usize;
        let preview_h = ((avail_w / cols as f32) * 0.54).clamp(210.0, 290.0);
        let outer_radius = (preview_h * 0.34).clamp(60.0, 92.0);

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .px_5()
                    .py_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                Icon::new(LucideIcon::ChartBar)
                                    .small()
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                div()
                                    .v_flex()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(self.t(&LocalizedMessage::new(
                                                keys::IDE_CHARTS_CATALOG_TITLE,
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(&LocalizedMessage::new(
                                                keys::IDE_CHARTS_CATALOG_SUB,
                                            ))),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .when(self.charts.preview_path.is_some(), |d| {
                                d.child(
                                    Button::new("charts-resume-editor")
                                        .outline()
                                        .xsmall()
                                        .label("Current Chart")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.charts.view_mode = ChartsViewMode::Editor;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("charts-catalog-close")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::X)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.charts.open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("charts-catalog-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_6()
                    .v_flex()
                    .gap_6()
                    .child(
                        div()
                            .w_full()
                            .v_flex()
                            .gap_5()
                            .children(self.charts.catalog_thumbs.chunks(cols).enumerate().map(
                                |(row_idx, chunk)| {
                                    let missing = cols.saturating_sub(chunk.len());
                                    div()
                                        .w_full()
                                        .h_flex()
                                        .items_stretch()
                                        .gap_5()
                                        .children(chunk.iter().enumerate().map(|(col_idx, (preset, _))| {
                                            let idx = row_idx * cols + col_idx;
                                            let preset_click = preset.clone();
                                            let mut thumb_spec = ChartSpec::sample(preset.kind);
                                            thumb_spec.stacked = preset.stacked;
                                            thumb_spec.horizontal = preset.horizontal;
                                            thumb_spec.donut = preset.donut;
                                            thumb_spec.title = String::new();
                                            thumb_spec.subtitle = String::new();
                                            thumb_spec.x_label = String::new();
                                            thumb_spec.y_label = String::new();
                                            thumb_spec.show_legend = false;
                                            thumb_spec.transparent_bg = true;
                                            thumb_spec.theme = ChartThemePreset::AppTheme;
                                            let native_thumb = render_native_gpui_chart(
                                                &format!("cat-{idx}"),
                                                &thumb_spec,
                                                false,
                                                outer_radius,
                                                cx,
                                            );
                                            div()
                                                .id(("charts-catalog-card", idx))
                                                .flex_1()
                                                .min_w(px(280.0))
                                                .p_4()
                                                .rounded(cx.theme().radius_lg)
                                                .border_1()
                                                .border_color(cx.theme().border)
                                                .bg(cx.theme().background)
                                                .hover(|s| s.border_color(cx.theme().primary))
                                                .cursor_pointer()
                                                .v_flex()
                                                .gap_3()
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_chart_from_preset(
                                                        &preset_click,
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .h(px(preview_h))
                                                        .rounded(cx.theme().radius)
                                                        .bg(cx.theme().secondary.opacity(0.35))
                                                        .border_1()
                                                        .border_color(cx.theme().border.opacity(0.6))
                                                        .overflow_hidden()
                                                        .child(native_thumb),
                                                )
                                                .child(
                                                    div()
                                                        .v_flex()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .h_flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .child(
                                                                    div()
                                                                        .text_sm()
                                                                        .font_weight(FontWeight::SEMIBOLD)
                                                                        .text_color(cx.theme().foreground)
                                                                        .child(preset.title),
                                                                )
                                                                .child(
                                                                    Tag::secondary()
                                                                        .xsmall()
                                                                        .child(preset.kind.label()),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(preset.subtitle),
                                                        ),
                                                )
                                        }))
                                        .children((0..missing).map(|_| {
                                            div().flex_1().min_w(px(280.0))
                                        }))
                                },
                            )),
                    )
                    .when(!saved_entries.is_empty(), |container| {
                        container.child(self.render_charts_gallery_view(saved_entries, cx))
                    }),
            )
            .into_any_element()
    }
}
