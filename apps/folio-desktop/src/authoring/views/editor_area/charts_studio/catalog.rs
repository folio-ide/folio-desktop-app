use super::native_chart::render_native_gpui_chart;
use super::{ChartCatalogPreset, ChartsViewMode};
use crate::shell::FolioShell;
use folio_authoring::charts::{
    ChartCandle, ChartKind, ChartSankeyLink, ChartSeries, ChartSpec, ChartThemePreset,
    scan_chart_bundles,
};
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

fn make_preset(
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    kind: ChartKind,
) -> ChartCatalogPreset {
    ChartCatalogPreset {
        id,
        title,
        subtitle,
        kind,
        stacked: false,
        horizontal: false,
        donut: false,
        smooth: true,
        step: false,
        pad_angle: 0.0,
        show_values: false,
        show_grid: true,
        fill_opacity: None,
        sample_variant: 0,
    }
}

impl ChartCatalogPreset {
    pub(super) fn build_spec(
        &self,
        theme: ChartThemePreset,
        width_px: u32,
        height_px: u32,
        transparent_bg: bool,
    ) -> ChartSpec {
        let mut spec = ChartSpec::sample(self.kind);
        spec.title = self.title.to_owned();
        spec.stacked = self.stacked;
        spec.horizontal = self.horizontal;
        spec.donut = self.donut;
        spec.smooth = self.smooth;
        spec.step = self.step;
        spec.pad_angle = self.pad_angle;
        spec.show_values = self.show_values;
        spec.show_grid = self.show_grid;
        if let Some(op) = self.fill_opacity {
            spec.fill_opacity = op;
        }
        spec.theme = theme;
        spec.width_px = width_px;
        spec.height_px = height_px;
        spec.transparent_bg = transparent_bg;

        match self.sample_variant {
            1 => {
                spec.categories = vec!["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                spec.series = vec![ChartSeries {
                    name: "Net Delta".to_owned(),
                    values: vec![34.0, -18.0, 52.0, -26.0, 41.0, 64.0],
                }];
            }
            2 => {
                spec.categories = vec!["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                spec.series = vec![
                    ChartSeries {
                        name: "Desktop".to_owned(),
                        values: vec![45.0, 62.0, 58.0, 74.0, 82.0, 96.0],
                    },
                    ChartSeries {
                        name: "Mobile".to_owned(),
                        values: vec![32.0, 48.0, 54.0, 61.0, 70.0, 79.0],
                    },
                    ChartSeries {
                        name: "Tablet".to_owned(),
                        values: vec![18.0, 24.0, 29.0, 33.0, 38.0, 44.0],
                    },
                ];
            }
            3 => {
                spec.categories = vec!["Speed", "Quality", "Scale", "UX", "Cost", "Docs"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                spec.series = vec![
                    ChartSeries {
                        name: "Target".to_owned(),
                        values: vec![88.0, 92.0, 78.0, 95.0, 72.0, 86.0],
                    },
                    ChartSeries {
                        name: "Baseline".to_owned(),
                        values: vec![64.0, 70.0, 62.0, 68.0, 80.0, 59.0],
                    },
                ];
            }
            4 => {
                spec.categories = vec!["Completion".to_owned()];
                spec.series = vec![ChartSeries {
                    name: "Progress".to_owned(),
                    values: vec![78.0],
                }];
            }
            5 => {
                spec.candles = vec![
                    ChartCandle { label: "D1".into(), open: 98.0, high: 108.0, low: 94.0, close: 105.0 },
                    ChartCandle { label: "D2".into(), open: 105.0, high: 112.0, low: 101.0, close: 102.0 },
                    ChartCandle { label: "D3".into(), open: 102.0, high: 116.0, low: 100.0, close: 114.0 },
                    ChartCandle { label: "D4".into(), open: 114.0, high: 119.0, low: 109.0, close: 111.0 },
                    ChartCandle { label: "D5".into(), open: 111.0, high: 124.0, low: 110.0, close: 122.0 },
                    ChartCandle { label: "D6".into(), open: 122.0, high: 129.0, low: 118.0, close: 126.0 },
                    ChartCandle { label: "D7".into(), open: 126.0, high: 130.0, low: 117.0, close: 119.0 },
                    ChartCandle { label: "D8".into(), open: 119.0, high: 134.0, low: 118.0, close: 132.0 },
                ];
            }
            6 => {
                spec.sankey_links = vec![
                    ChartSankeyLink { source: "Organic".into(), target: "Landing".into(), value: 52.0 },
                    ChartSankeyLink { source: "Referral".into(), target: "Landing".into(), value: 28.0 },
                    ChartSankeyLink { source: "Direct".into(), target: "Docs".into(), value: 24.0 },
                    ChartSankeyLink { source: "Landing".into(), target: "Signup".into(), value: 46.0 },
                    ChartSankeyLink { source: "Landing".into(), target: "Bounce".into(), value: 34.0 },
                    ChartSankeyLink { source: "Docs".into(), target: "Signup".into(), value: 18.0 },
                    ChartSankeyLink { source: "Signup".into(), target: "Active".into(), value: 51.0 },
                    ChartSankeyLink { source: "Signup".into(), target: "Churn".into(), value: 13.0 },
                ];
            }
            _ => {}
        }

        spec
    }
}

pub(super) fn catalog_presets() -> Vec<ChartCatalogPreset> {
    let bar = make_preset("bar", "Vertical Bar", "Standard vertical category bars", ChartKind::Bar);

    let mut bar_labeled = make_preset("bar-labeled", "Labeled Bar", "Vertical bars with numeric value labels", ChartKind::Bar);
    bar_labeled.show_values = true;

    let mut bar_stacked = make_preset("bar-stacked", "Stacked Bar", "Stacked series showing cumulative totals", ChartKind::Bar);
    bar_stacked.stacked = true;
    bar_stacked.sample_variant = 2;

    let mut bar_grouped = make_preset("bar-grouped", "Grouped Multi-Series Bar", "Side-by-side comparison across 3 series", ChartKind::Bar);
    bar_grouped.sample_variant = 2;

    let mut bar_horiz = make_preset("bar-horizontal", "Horizontal Bar", "Left-aligned horizontal bars for rankings", ChartKind::Bar);
    bar_horiz.horizontal = true;

    let mut bar_horiz_stacked = make_preset("bar-horizontal-stacked", "Horizontal Stacked Bar", "Horizontal stacked breakdown across stages", ChartKind::Bar);
    bar_horiz_stacked.horizontal = true;
    bar_horiz_stacked.stacked = true;
    bar_horiz_stacked.sample_variant = 2;

    let mut bar_negative = make_preset("bar-negative", "Diverging / Negative Bar", "Positive & negative deltas around zero baseline", ChartKind::Bar);
    bar_negative.sample_variant = 1;

    let mut bar_soft = make_preset("bar-soft", "Minimal Bar (No Grid)", "Clean borderless vertical bars without grid", ChartKind::Bar);
    bar_soft.show_grid = false;
    bar_soft.fill_opacity = Some(0.85);

    let line_smooth = make_preset("line-smooth", "Smooth Line", "Natural cubic spline curve with data dots", ChartKind::Line);

    let mut line_linear = make_preset("line-linear", "Linear Line", "Crisp straight segments between data points", ChartKind::Line);
    line_linear.smooth = false;

    let mut line_step = make_preset("line-step", "Step Line", "Step-after discrete transitions over time", ChartKind::Line);
    line_step.smooth = false;
    line_step.step = true;

    let mut line_multi = make_preset("line-multi", "Multi-Series Line", "Three overlaid trend lines sharing one axis", ChartKind::Line);
    line_multi.sample_variant = 2;

    let mut line_labeled = make_preset("line-labeled", "Labeled Line", "Smooth trend curve with point value callouts", ChartKind::Line);
    line_labeled.show_values = true;

    let mut line_minimal = make_preset("line-minimal", "Minimal Sparkline", "Grid-free linear trend line", ChartKind::Line);
    line_minimal.show_grid = false;
    line_minimal.smooth = false;

    let area_smooth = make_preset("area-smooth", "Smooth Area", "Soft filled curve highlighting volume", ChartKind::Area);

    let mut area_linear = make_preset("area-linear", "Linear Area", "Polygonal filled area between points", ChartKind::Area);
    area_linear.smooth = false;

    let mut area_step = make_preset("area-step", "Step Area", "Stepped filled area for discrete levels", ChartKind::Area);
    area_step.smooth = false;
    area_step.step = true;

    let mut area_stacked = make_preset("area-stacked", "Stacked Area", "Cumulative layered areas across 3 series", ChartKind::Area);
    area_stacked.stacked = true;
    area_stacked.sample_variant = 2;

    let mut area_step_stacked = make_preset("area-step-stacked", "Stacked Step Area", "Cumulative stepped areas across 3 series", ChartKind::Area);
    area_step_stacked.stacked = true;
    area_step_stacked.smooth = false;
    area_step_stacked.step = true;
    area_step_stacked.sample_variant = 2;

    let pie = make_preset("pie", "Pie Chart", "Classic circular category proportions", ChartKind::Pie);

    let mut pie_labeled = make_preset("pie-labeled", "Labeled Pie", "Pie slices with numeric value labels", ChartKind::Pie);
    pie_labeled.show_values = true;

    let mut pie_spaced = make_preset("pie-spaced", "Spaced Pie", "Pie slices separated by clean pad angles", ChartKind::Pie);
    pie_spaced.pad_angle = 0.05;

    let mut donut = make_preset("donut", "Donut Chart", "Ring chart with balanced central cutout", ChartKind::Pie);
    donut.donut = true;

    let mut donut_spaced = make_preset("donut-spaced", "Spaced Donut", "Segmented ring with pad angle separation", ChartKind::Pie);
    donut_spaced.donut = true;
    donut_spaced.pad_angle = 0.05;

    let mut donut_labeled = make_preset("donut-labeled", "Labeled Donut", "Ring chart displaying slice values", ChartKind::Pie);
    donut_labeled.donut = true;
    donut_labeled.show_values = true;

    let arc_multi = make_preset("arc-rings", "Concentric Arc Rings", "Multi-ring radial progress arcs (plot::shape::Arc)", ChartKind::ArcGauge);

    let mut arc_single = make_preset("arc-gauge", "Single Gauge Arc", "Hero semi-circular gauge indicator", ChartKind::ArcGauge);
    arc_single.sample_variant = 4;

    let mut radar_filled = make_preset("radar-filled", "Radar Polygon", "Filled multi-axis spider comparison", ChartKind::Radar);
    radar_filled.sample_variant = 3;

    let mut radar_lines = make_preset("radar-lines", "Radar Lines Only", "Crisp spider outline without polygon fill", ChartKind::Radar);
    radar_lines.sample_variant = 3;
    radar_lines.fill_opacity = Some(0.0);

    let mut radar_minimal = make_preset("radar-minimal", "Radar (No Grid)", "Polygon radar without concentric web rings", ChartKind::Radar);
    radar_minimal.show_grid = false;

    let mut radial_line = make_preset("radial-line", "Radial Line Polar", "Polar radial polygon with concentric rings", ChartKind::RadialLine);
    radial_line.sample_variant = 3;

    let mut radial_line_clean = make_preset("radial-line-clean", "Radial Line (No Grid)", "Clean polar radial shape without rings", ChartKind::RadialLine);
    radial_line_clean.show_grid = false;

    let candlestick = make_preset("candlestick", "Candlestick OHLC", "5-period financial open-high-low-close bars", ChartKind::Candlestick);

    let mut candlestick_ext = make_preset("candlestick-extended", "Candlestick Trend", "Extended 8-period OHLC market sequence", ChartKind::Candlestick);
    candlestick_ext.sample_variant = 5;

    let sankey = make_preset("sankey", "Sankey Flow", "Weighted flow paths between source & target", ChartKind::Sankey);

    let mut sankey_pipeline = make_preset("sankey-pipeline", "Sankey Multi-Stage", "3-stage conversion & funnel network", ChartKind::Sankey);
    sankey_pipeline.sample_variant = 6;

    vec![
        bar,
        bar_labeled,
        bar_stacked,
        bar_grouped,
        bar_horiz,
        bar_horiz_stacked,
        bar_negative,
        bar_soft,
        line_smooth,
        line_linear,
        line_step,
        line_multi,
        line_labeled,
        line_minimal,
        area_smooth,
        area_linear,
        area_step,
        area_stacked,
        area_step_stacked,
        pie,
        pie_labeled,
        pie_spaced,
        donut,
        donut_spaced,
        donut_labeled,
        arc_multi,
        arc_single,
        radar_filled,
        radar_lines,
        radar_minimal,
        radial_line,
        radial_line_clean,
        candlestick,
        candlestick_ext,
        sankey,
        sankey_pipeline,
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
        let outer_radius = (preview_h * 0.24).clamp(44.0, 66.0);
        let filtered_thumbs: Vec<&ChartCatalogPreset> = self
            .charts
            .catalog_thumbs
            .iter()
            .map(|(p, _)| p)
            .filter(|p| {
                self.charts
                    .catalog_filter
                    .is_none_or(|kind| p.kind == kind)
            })
            .collect();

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
                            .h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("charts-filter-all")
                                    .outline()
                                    .xsmall()
                                    .when(self.charts.catalog_filter.is_none(), |b| b.primary())
                                    .label(format!("All ({})", self.charts.catalog_thumbs.len()))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.charts.catalog_filter = None;
                                        cx.notify();
                                    })),
                            )
                            .children(ChartKind::ALL.into_iter().map(|kind| {
                                let count = self
                                    .charts
                                    .catalog_thumbs
                                    .iter()
                                    .filter(|(p, _)| p.kind == kind)
                                    .count();
                                let active = self.charts.catalog_filter == Some(kind);
                                Button::new(("charts-filter-kind", kind as usize))
                                    .outline()
                                    .xsmall()
                                    .when(active, |b| b.primary())
                                    .label(format!("{} ({count})", kind.label()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.charts.catalog_filter = Some(kind);
                                        cx.notify();
                                    }))
                            })),
                    )
                    .child(
                        div()
                            .w_full()
                            .v_flex()
                            .gap_5()
                            .children(filtered_thumbs.chunks(cols).enumerate().map(
                                |(row_idx, chunk)| {
                                    let missing = cols.saturating_sub(chunk.len());
                                    div()
                                        .w_full()
                                        .h_flex()
                                        .items_stretch()
                                        .gap_5()
                                        .children(chunk.iter().enumerate().map(|(col_idx, preset)| {
                                            let idx = row_idx * cols + col_idx;
                                            let preset_click = (*preset).clone();
                                            let mut thumb_spec = preset.build_spec(
                                                ChartThemePreset::AppTheme,
                                                640,
                                                400,
                                                true,
                                            );
                                            thumb_spec.title = String::new();
                                            thumb_spec.subtitle = String::new();
                                            thumb_spec.x_label = String::new();
                                            thumb_spec.y_label = String::new();
                                            thumb_spec.show_legend = false;
                                            let native_thumb = render_native_gpui_chart(
                                                &format!("cat-{}-{}", preset.id, idx),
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
                                                .hover(|s| {
                                                    s.border_color(cx.theme().primary)
                                                        .bg(cx.theme().secondary.opacity(0.28))
                                                        .shadow_md()
                                                })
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
