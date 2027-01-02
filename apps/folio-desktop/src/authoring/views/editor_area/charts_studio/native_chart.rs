//! Native GPUI chart rendering (`gpui_kit::component::chart`) with dynamic per-chart
//! theme resolution (defaulting to the active application theme).

use folio_authoring::charts::{ChartKind, ChartPalette, ChartSpec, ChartThemePreset};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::chart::{
    AreaChart, BarChart, CandlestickChart, LineChart, PieChart, RadarChart, SankeyChart,
};
use gpui_kit::component::plot::shape::{Arc, ArcData, BarAlignment, RadialLine, SankeyLink};
use gpui_kit::gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, canvas, div, px,
};
use std::f32::consts::{PI, TAU};
use gpui_kit::prelude::FluentBuilder as _;
use std::collections::HashMap;

#[derive(Clone)]
pub(super) struct LiveChartPalette {
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub series: Vec<Hsla>,
    pub bullish: Hsla,
    pub bearish: Hsla,
}

fn format_chart_value(v: f64) -> String {
    let abs = v.abs();
    if abs >= 1_000_000.0 {
        return format!("{:.1}M", v / 1_000_000.0);
    }
    if abs >= 10_000.0 {
        return format!("{:.1}k", v / 1_000.0);
    }
    if (v - v.round()).abs() < 0.005 {
        format!("{:.0}", v)
    } else {
        format!("{:.2}", v)
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn dynamic_tick_stride(count: usize) -> usize {
    if count <= 8 {
        1
    } else if count <= 16 {
        2
    } else {
        (count / 8).max(2)
    }
}

fn hsla_from_hex(hex: &str) -> Hsla {
    let trimmed = hex.trim().trim_start_matches('#');
    let val = u32::from_str_radix(trimmed, 16).unwrap_or(0x2563EB);
    gpui_kit::gpui::rgb(val).into()
}

fn hex_from_hsla(c: Hsla) -> String {
    let rgba = c.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Resolves the live GPUI colors for `spec`: when `ChartThemePreset::AppTheme` is active
/// (and no custom palette override is set), reads colors dynamically from `cx.theme()`.
pub(super) fn resolve_live_palette(spec: &ChartSpec, cx: &App) -> LiveChartPalette {
    if spec.custom_palette.is_none() && spec.theme == ChartThemePreset::AppTheme {
        let th = cx.theme();
        return LiveChartPalette {
            background: th.background,
            foreground: th.foreground,
            muted: th.muted_foreground,
            border: th.border,
            series: vec![th.chart_1, th.chart_2, th.chart_3, th.chart_4, th.chart_5],
            bullish: th.green,
            bearish: th.red,
        };
    }

    let p = spec.effective_palette();
    let series = if p.series.is_empty() {
        vec![cx.theme().chart_1]
    } else {
        p.series.iter().map(|h| hsla_from_hex(h)).collect()
    };
    LiveChartPalette {
        background: hsla_from_hex(&p.background),
        foreground: hsla_from_hex(&p.foreground),
        muted: hsla_from_hex(&p.muted),
        border: hsla_from_hex(&p.grid),
        series,
        bullish: hsla_from_hex(&p.bullish),
        bearish: hsla_from_hex(&p.bearish),
    }
}

/// Returns a [`ChartSpec`] with `AppTheme` materialized into concrete hex colors from
/// `cx.theme()` so exported SVG/PNG files match the live application theme.
pub(super) fn resolve_export_spec_for_theme(spec: &ChartSpec, cx: &App) -> ChartSpec {
    let mut out = spec.clone();
    if out.custom_palette.is_none() && out.theme == ChartThemePreset::AppTheme {
        let th = cx.theme();
        out.custom_palette = Some(ChartPalette {
            background: hex_from_hsla(th.background),
            foreground: hex_from_hsla(th.foreground),
            muted: hex_from_hsla(th.muted_foreground),
            grid: hex_from_hsla(th.border),
            axis: hex_from_hsla(th.muted_foreground),
            series: vec![
                hex_from_hsla(th.chart_1),
                hex_from_hsla(th.chart_2),
                hex_from_hsla(th.chart_3),
                hex_from_hsla(th.chart_4),
                hex_from_hsla(th.chart_5),
            ],
            bullish: hex_from_hsla(th.green),
            bearish: hex_from_hsla(th.red),
        });
    }
    out
}

#[derive(Clone)]
struct ChartRowDatum {
    label: SharedString,
    value: f64,
    color: Hsla,
}

#[derive(Clone)]
struct CandleDatum {
    label: SharedString,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
}

#[derive(Clone)]
struct SankeyNodeDatum {
    label: SharedString,
    color: Hsla,
}

fn series_color(palette: &LiveChartPalette, idx: usize) -> Hsla {
    palette.series[idx % palette.series.len()]
}

/// Renders the native `gpui_kit::component::chart` widget for `spec` with its native animations.
pub(super) fn render_native_gpui_chart(
    id_prefix: &str,
    spec: &ChartSpec,
    interactive: bool,
    outer_radius: f32,
    cx: &App,
) -> AnyElement {
    let palette = resolve_live_palette(spec, cx);
    let primary_color = series_color(&palette, 0);

    let rows: Vec<ChartRowDatum> = if let Some(first) = spec.series.first() {
        spec.categories
            .iter()
            .enumerate()
            .map(|(i, cat)| ChartRowDatum {
                label: SharedString::from(cat.clone()),
                value: first.values.get(i).copied().unwrap_or(0.0),
                color: series_color(&palette, i),
            })
            .collect()
    } else {
        Vec::new()
    };

    let chart_el: AnyElement = match spec.kind {
        ChartKind::Bar => {
            let bar_alpha = spec.fill_opacity.clamp(0.2, 1.0);
            let bar_rows: Vec<ChartRowDatum> = if spec.series.len() > 1 && !spec.stacked {
                let mut grouped = Vec::new();
                for (ci, cat) in spec.categories.iter().enumerate() {
                    for (si, s) in spec.series.iter().enumerate() {
                        grouped.push(ChartRowDatum {
                            label: SharedString::from(format!("{cat}·{}", si + 1)),
                            value: s.values.get(ci).copied().unwrap_or(0.0),
                            color: series_color(&palette, si),
                        });
                    }
                }
                grouped
            } else if spec.stacked && spec.series.len() > 1 {
                spec.categories
                    .iter()
                    .enumerate()
                    .map(|(ci, cat)| {
                        let sum: f64 = spec
                            .series
                            .iter()
                            .map(|s| s.values.get(ci).copied().unwrap_or(0.0).max(0.0))
                            .sum();
                        ChartRowDatum {
                            label: SharedString::from(cat.clone()),
                            value: sum,
                            color: series_color(&palette, ci),
                        }
                    })
                    .collect()
            } else {
                rows
            };
            let tick_stride = if spec.series.len() > 1 && !spec.stacked {
                spec.series.len()
            } else {
                1
            };
            let mut chart = BarChart::new(bar_rows)
                .id(SharedString::from(format!("{id_prefix}-bar")))
                .band(|r| r.label.clone())
                .value(|r| r.value)
                .alignment(if spec.horizontal {
                    BarAlignment::Left
                } else {
                    BarAlignment::Bottom
                })
                .fill(move |r, _, _, _| {
                    let mut c = r.color;
                    c.a = bar_alpha;
                    c
                })
                .value_axis(true)
                .grid(spec.show_grid)
                .tick_margin(tick_stride)
                .tooltip_title(|r| r.label.clone())
                .tooltip_value(|_, v| SharedString::from(format_chart_value(v)))
                .interactive(interactive);
            if spec.show_values {
                chart = chart.label(|r| format_chart_value(r.value));
            }
            chart.into_any_element()
        }
        ChartKind::Line => {
            if spec.series.len() > 1 {
                let mut min_v = 0.0_f64;
                let mut max_v = 1.0_f64;
                for s in &spec.series {
                    for &v in &s.values {
                        min_v = min_v.min(v);
                        max_v = max_v.max(v);
                    }
                }
                let max_v = (max_v * 1.1).max(1.0);
                let mut stack_div = div().relative().size_full();
                for (si, s) in spec.series.iter().enumerate() {
                    let col = series_color(&palette, si);
                    let layer: Vec<ChartRowDatum> = spec
                        .categories
                        .iter()
                        .enumerate()
                        .map(|(ci, cat)| ChartRowDatum {
                            label: SharedString::from(cat.clone()),
                            value: s.values.get(ci).copied().unwrap_or(0.0),
                            color: col,
                        })
                        .collect();
                    let stride = dynamic_tick_stride(layer.len());
                    let chart = LineChart::new(layer)
                        .id(SharedString::from(format!("{id_prefix}-line-{si}")))
                        .x(|r| r.label.clone())
                        .y(|r| r.value)
                        .y_domain(min_v, max_v)
                        .stroke(col)
                        .x_axis(true)
                        .y_axis(true)
                        .grid(si == 0 && spec.show_grid)
                        .tick_margin(stride)
                        .dot()
                        .tooltip_title(|r| r.label.clone())
                        .tooltip_value(|_, v| SharedString::from(format_chart_value(v)))
                        .interactive(interactive && si == 0);
                    let el = if spec.step {
                        chart.step_after().into_any_element()
                    } else if spec.smooth {
                        chart.natural().into_any_element()
                    } else {
                        chart.linear().into_any_element()
                    };
                    stack_div = stack_div.child(div().absolute().inset_0().size_full().child(el));
                }
                stack_div.into_any_element()
            } else {
                let stride = dynamic_tick_stride(rows.len());
                let chart = LineChart::new(rows)
                    .id(SharedString::from(format!("{id_prefix}-line-0")))
                    .x(|r| r.label.clone())
                    .y(|r| r.value)
                    .stroke(primary_color)
                    .y_axis(true)
                    .grid(spec.show_grid)
                    .tick_margin(stride)
                    .dot()
                    .tooltip_title(|r| r.label.clone())
                    .tooltip_value(|_, v| SharedString::from(format_chart_value(v)))
                    .interactive(interactive);
                if spec.step {
                    chart.step_after().into_any_element()
                } else if spec.smooth {
                    chart.natural().into_any_element()
                } else {
                    chart.linear().into_any_element()
                }
            }
        }
        ChartKind::Area => {
            if spec.stacked && spec.series.len() > 1 {
                let cat_count = spec.categories.len().max(1);
                let mut cumulative: Vec<Vec<ChartRowDatum>> = Vec::with_capacity(spec.series.len());
                let mut running = vec![0.0_f64; cat_count];
                for (si, s) in spec.series.iter().enumerate() {
                    let col = series_color(&palette, si);
                    let mut layer = Vec::with_capacity(cat_count);
                    for (ci, cat) in spec.categories.iter().enumerate() {
                        running[ci] += s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                        layer.push(ChartRowDatum {
                            label: SharedString::from(cat.clone()),
                            value: running[ci],
                            color: col,
                        });
                    }
                    cumulative.push(layer);
                }
                let max_sum = running.into_iter().fold(1.0_f64, f64::max) * 1.1;
                let mut stack_div = div().relative().size_full();
                for (si, layer) in cumulative.into_iter().enumerate().rev() {
                    let stroke_col = series_color(&palette, si);
                    let mut fill_col = stroke_col;
                    fill_col.a = spec.fill_opacity.clamp(0.22, 0.85);
                    let stride = dynamic_tick_stride(layer.len());
                    let chart = AreaChart::new(layer)
                        .id(SharedString::from(format!("{id_prefix}-area-{si}")))
                        .x(|r| r.label.clone())
                        .y(|r| r.value)
                        .y_domain(0.0, max_sum)
                        .stroke(stroke_col)
                        .fill(fill_col)
                        .x_axis(true)
                        .y_axis(true)
                        .grid(si == 0 && spec.show_grid)
                        .tick_margin(stride)
                        .tooltip_title(|r| r.label.clone())
                        .tooltip_value(|_, _, v| SharedString::from(format_chart_value(v)))
                        .interactive(interactive && si == 0);
                    let el = if spec.step {
                        chart.step_after().into_any_element()
                    } else if spec.smooth {
                        chart.natural().into_any_element()
                    } else {
                        chart.linear().into_any_element()
                    };
                    stack_div = stack_div.child(div().absolute().inset_0().size_full().child(el));
                }
                stack_div.into_any_element()
            } else {
                let mut fill_col = primary_color;
                fill_col.a = spec.fill_opacity.clamp(0.08, 0.9);
                let stride = dynamic_tick_stride(rows.len());
                let chart = AreaChart::new(rows)
                    .id(SharedString::from(format!("{id_prefix}-area-0")))
                    .x(|r| r.label.clone())
                    .y(|r| r.value)
                    .stroke(primary_color)
                    .fill(fill_col)
                    .y_axis(true)
                    .grid(spec.show_grid)
                    .tick_margin(stride)
                    .tooltip_title(|r| r.label.clone())
                    .tooltip_value(|_, _, v| SharedString::from(format_chart_value(v)))
                    .interactive(interactive);
                if spec.step {
                    chart.step_after().into_any_element()
                } else if spec.smooth {
                    chart.natural().into_any_element()
                } else {
                    chart.linear().into_any_element()
                }
            }
        }
        ChartKind::Pie => {
            let show_vals = spec.show_values || outer_radius >= 70.0;
            let total: f64 = rows.iter().map(|r| r.value.max(0.0)).sum::<f64>().max(0.0001);
            let mut chart = PieChart::new(rows)
                .id(SharedString::from(format!("{id_prefix}-pie")))
                .value(|r| r.value.max(0.0) as f32)
                .color(|r| r.color)
                .label(move |r| {
                    if show_vals {
                        let pct = (r.value.max(0.0) / total) * 100.0;
                        SharedString::from(format!(
                            "{}: {} ({pct:.0}%)",
                            r.label,
                            format_chart_value(r.value)
                        ))
                    } else {
                        r.label.clone()
                    }
                })
                .tooltip_name(|r| r.label.clone())
                .tooltip_value(|_, v, pct| {
                    SharedString::from(format!("{} ({:.1}%)", format_chart_value(f64::from(v)), pct))
                })
                .label_gap(if outer_radius <= 0.0 || outer_radius < 70.0 {
                    10.0
                } else {
                    15.0
                })
                .pad_angle(spec.pad_angle.clamp(0.0, 0.15))
                .interactive(interactive);
            if outer_radius > 0.0 {
                chart = chart.outer_radius(outer_radius);
            }
            if spec.donut {
                chart = chart.inner_radius_ratio(0.55);
            }
            chart.into_any_element()
        }
        ChartKind::Radar => {
            #[derive(Clone)]
            struct RadarMultiDatum {
                label: SharedString,
                values: Vec<f64>,
            }
            let radar_rows: Vec<RadarMultiDatum> = spec
                .categories
                .iter()
                .enumerate()
                .map(|(ci, cat)| RadarMultiDatum {
                    label: SharedString::from(cat.clone()),
                    values: spec
                        .series
                        .iter()
                        .map(|s| s.values.get(ci).copied().unwrap_or(0.0))
                        .collect(),
                })
                .collect();
            let mut chart = RadarChart::new(radar_rows)
                .id(SharedString::from(format!("{id_prefix}-radar")))
                .label(|r| r.label.clone())
                .label_color(palette.muted)
                .grid(spec.show_grid)
                .dot()
                .interactive(interactive);
            if outer_radius > 0.0 {
                chart = chart.outer_radius(outer_radius);
            }
            for si in 0..spec.series.len().max(1) {
                let col = series_color(&palette, si);
                let mut fill_col = col;
                fill_col.a = spec.fill_opacity.clamp(0.0, 0.85);
                chart = chart
                    .value(move |r| r.values.get(si).copied().unwrap_or(0.0))
                    .stroke(col)
                    .fill(fill_col);
            }
            chart.into_any_element()
        }
        ChartKind::RadialLine => {
            let series_data: Vec<(Vec<f32>, Hsla)> = spec
                .series
                .iter()
                .enumerate()
                .map(|(si, s)| {
                    let vals = (0..spec.categories.len().max(3))
                        .map(|i| s.values.get(i).copied().unwrap_or(0.0).max(0.0) as f32)
                        .collect();
                    (vals, series_color(&palette, si))
                })
                .collect();
            let max_val = series_data
                .iter()
                .flat_map(|(v, _)| v.iter().copied())
                .fold(1.0_f32, f32::max)
                * 1.1;
            let count = spec.categories.len().max(3);
            let grid_color = palette.border;
            let show_grid = spec.show_grid;
            let fill_alpha = spec.fill_opacity.clamp(0.1, 0.45);
            let stroke_w = spec.stroke_width.max(1.5);
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let max_r = (bounds.size.width.as_f32().min(bounds.size.height.as_f32()) * 0.38)
                        .max(18.0);
                    if show_grid {
                        for ring in 1..=4 {
                            let rr = max_r * (ring as f32 / 4.0);
                            let ring_pts = vec![rr; 32];
                            RadialLine::new()
                                .data(ring_pts)
                                .angle(|_, i| Some(i as f32 * TAU / 32.0))
                                .radius(|r, _| Some(*r))
                                .closed()
                                .stroke(grid_color)
                                .stroke_width(px(1.0))
                                .paint(&bounds, window);
                        }
                    }
                    for (vals, col) in &series_data {
                        let mut fill_col = *col;
                        fill_col.a = fill_alpha;
                        RadialLine::new()
                            .data(vals.clone())
                            .angle(move |_, i| Some(i as f32 * TAU / count as f32))
                            .radius(move |v, _| Some((*v / max_val).clamp(0.0, 1.0) * max_r))
                            .closed()
                            .fill(fill_col)
                            .stroke(*col)
                            .stroke_width(px(stroke_w))
                            .dot()
                            .dot_size(px(5.0))
                            .dot_fill(*col)
                            .paint(&bounds, window);
                    }
                },
            )
            .size_full()
            .into_any_element()
        }
        ChartKind::ArcGauge => {
            let gauge_rows: Vec<(f32, Hsla)> = rows
                .iter()
                .take(5)
                .map(|r| (r.value.max(0.0) as f32, r.color))
                .collect();
            let max_val = gauge_rows
                .iter()
                .map(|(v, _)| *v)
                .fold(100.0_f32, f32::max)
                .max(1.0);
            let track_col = {
                let mut c = palette.border;
                c.a = 0.45;
                c
            };
            let chips: Vec<(String, f32, Hsla)> = rows
                .iter()
                .take(5)
                .map(|r| (r.label.to_string(), r.value.max(0.0) as f32, r.color))
                .collect();
            let canvas_el = canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let max_r = (bounds.size.width.as_f32().min(bounds.size.height.as_f32()) * 0.39)
                        .max(20.0);
                    let n = gauge_rows.len().max(1);
                    let band_w = ((max_r * 0.72) / n as f32).clamp(6.0, 20.0);
                    let gap = 4.0_f32;
                    let start = -PI * 0.65;
                    let full_sweep = PI * 1.3;
                    for (i, (val, col)) in gauge_rows.iter().enumerate() {
                        let outer_r = max_r - i as f32 * (band_w + gap * 0.5);
                        let inner_r = (outer_r - band_w + gap).max(6.0);
                        if outer_r <= inner_r {
                            break;
                        }
                        let arc = Arc::new().inner_radius(inner_r).outer_radius(outer_r);
                        let bg_data = ArcData::new(&(), i, 1.0, start, start + full_sweep);
                        arc.paint(&bg_data, track_col, &bounds, window);
                        let frac = (*val / max_val).clamp(0.05, 1.0);
                        let fg_data =
                            ArcData::new(&(), i, *val, start, start + full_sweep * frac);
                        arc.paint(&fg_data, *col, &bounds, window);
                    }
                },
            )
            .flex_1()
            .min_h_0()
            .w_full();
            div()
                .size_full()
                .v_flex()
                .child(canvas_el)
                .child(
                    div()
                        .w_full()
                        .pt_1()
                        .h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_2()
                        .children(chips.into_iter().map(|(label, val, col)| {
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(col))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(palette.foreground)
                                        .child(format!("{label}: {val:.0}")),
                                )
                        })),
                )
                .into_any_element()
        }
        ChartKind::Candlestick => {
            let candles: Vec<CandleDatum> = spec
                .candles
                .iter()
                .map(|c| CandleDatum {
                    label: SharedString::from(c.label.clone()),
                    open: c.open,
                    high: c.high,
                    low: c.low,
                    close: c.close,
                })
                .collect();
            CandlestickChart::new(candles)
                .id(SharedString::from(format!("{id_prefix}-candle")))
                .x(|c| c.label.clone())
                .open(|c| c.open)
                .high(|c| c.high)
                .low(|c| c.low)
                .close(|c| c.close)
                .grid(spec.show_grid)
                .tick_margin(dynamic_tick_stride(spec.candles.len()))
                .interactive(interactive)
                .into_any_element()
        }
        ChartKind::Sankey => {
            let mut node_idx: HashMap<String, usize> = HashMap::new();
            let mut nodes: Vec<SankeyNodeDatum> = Vec::new();
            let mut links: Vec<SankeyLink> = Vec::new();
            for link in &spec.sankey_links {
                let s_idx = *node_idx.entry(link.source.clone()).or_insert_with(|| {
                    let i = nodes.len();
                    nodes.push(SankeyNodeDatum {
                        label: SharedString::from(link.source.clone()),
                        color: series_color(&palette, i),
                    });
                    i
                });
                let t_idx = *node_idx.entry(link.target.clone()).or_insert_with(|| {
                    let i = nodes.len();
                    nodes.push(SankeyNodeDatum {
                        label: SharedString::from(link.target.clone()),
                        color: series_color(&palette, i),
                    });
                    i
                });
                links.push(SankeyLink::new(s_idx, t_idx, link.value.max(0.1)));
            }
            SankeyChart::new(nodes, links)
                .id(SharedString::from(format!("{id_prefix}-sankey")))
                .node_label(|n| n.label.clone())
                .node_color(|n| n.color)
                .link_opacity(spec.fill_opacity.clamp(0.15, 0.85))
                .interactive(interactive)
                .into_any_element()
        }
    };

    let has_header = !spec.title.trim().is_empty() || !spec.subtitle.trim().is_empty();
    let legend_items: Vec<(String, Hsla)> = if spec.show_legend {
        match spec.kind {
            ChartKind::Pie | ChartKind::ArcGauge => spec
                .categories
                .iter()
                .enumerate()
                .map(|(i, c)| (c.clone(), series_color(&palette, i)))
                .collect(),
            ChartKind::Candlestick => vec![
                ("Bullish".to_owned(), palette.bullish),
                ("Bearish".to_owned(), palette.bearish),
            ],
            ChartKind::Sankey => Vec::new(),
            _ => spec
                .series
                .iter()
                .enumerate()
                .map(|(i, s)| (s.name.clone(), series_color(&palette, i)))
                .collect(),
        }
    } else {
        Vec::new()
    };

    div()
        .size_full()
        .v_flex()
        .p_3()
        .rounded(cx.theme().radius_lg)
        .when(!spec.transparent_bg, |d| {
            d.bg(palette.background)
                .border_1()
                .border_color(palette.border)
        })
        .when(has_header, |d| {
            d.child(
                div()
                    .w_full()
                    .v_flex()
                    .items_center()
                    .pb_2()
                    .when(!spec.title.trim().is_empty(), |h| {
                        h.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.foreground)
                                .child(spec.title.clone()),
                        )
                    })
                    .when(!spec.subtitle.trim().is_empty(), |h| {
                        h.child(
                            div()
                                .text_xs()
                                .text_color(palette.muted)
                                .child(spec.subtitle.clone()),
                        )
                    }),
            )
        })
        .child(div().flex_1().min_h_0().w_full().child(chart_el))
        .when(!legend_items.is_empty(), |d| {
            d.child(
                div()
                    .w_full()
                    .pt_2()
                    .h_flex()
                    .items_center()
                    .justify_center()
                    .flex_wrap()
                    .gap_3()
                    .children(legend_items.into_iter().map(|(name, color)| {
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().w(px(10.0)).h(px(10.0)).rounded(px(2.0)).bg(color))
                            .child(div().text_xs().text_color(palette.foreground).child(name))
                    })),
            )
        })
        .into_any_element()
}
