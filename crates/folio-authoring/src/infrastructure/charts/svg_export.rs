//! Standalone SVG and PNG renderer for [`ChartSpec`] honoring per-chart dimensions and theme.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt::Write as _;

use super::model::{ChartKind, ChartPalette, ChartSpec};

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn series_color(palette: &ChartPalette, idx: usize) -> &str {
    if palette.series.is_empty() {
        "#2563EB"
    } else {
        &palette.series[idx % palette.series.len()]
    }
}

/// Renders a [`ChartSpec`] into a self-contained SVG string at the configured `width_px` × `height_px`.
///
/// # Errors
///
/// Returns an error description if rendering fails due to invalid dimensions or empty data.
pub fn render_chart_svg(spec: &ChartSpec) -> Result<String, String> {
    let w = f64::from(spec.width_px.max(240));
    let h = f64::from(spec.height_px.max(180));
    let palette = spec.effective_palette();

    let mut out = String::with_capacity(4096);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="Inter, system-ui, -apple-system, sans-serif">"#
    );
    if !spec.transparent_bg {
        let _ = writeln!(
            out,
            r#"  <rect x="0" y="0" width="{w}" height="{h}" rx="8" fill="{}"/>"#,
            palette.background
        );
    }

    let mut top = 28.0_f64;
    if !spec.title.trim().is_empty() {
        let _ = writeln!(
            out,
            r#"  <text x="{}" y="{top}" text-anchor="middle" font-size="16" font-weight="600" fill="{}">{}</text>"#,
            w / 2.0,
            palette.foreground,
            xml_escape(spec.title.trim())
        );
        top += 20.0;
    }
    if !spec.subtitle.trim().is_empty() {
        let _ = writeln!(
            out,
            r#"  <text x="{}" y="{top}" text-anchor="middle" font-size="12" fill="{}">{}</text>"#,
            w / 2.0,
            palette.muted,
            xml_escape(spec.subtitle.trim())
        );
        top += 18.0;
    }

    let legend_h = if spec.show_legend { 28.0 } else { 8.0 };
    let is_polar_or_flow = matches!(
        spec.kind,
        ChartKind::Pie
            | ChartKind::Radar
            | ChartKind::RadialLine
            | ChartKind::ArcGauge
            | ChartKind::Sankey
    );
    let pad_l = if is_polar_or_flow {
        36.0
    } else if spec.kind == ChartKind::Bar && spec.horizontal {
        76.0
    } else {
        64.0
    };
    let pad_r = 28.0;
    let pad_b = if is_polar_or_flow {
        24.0 + legend_h
    } else {
        48.0 + legend_h
    };
    let pw = (w - pad_l - pad_r).max(60.0);
    let ph = (h - top - pad_b).max(60.0);

    match spec.kind {
        ChartKind::Bar | ChartKind::Line | ChartKind::Area => {
            render_cartesian(&mut out, spec, &palette, pad_l, top, pw, ph);
        }
        ChartKind::Pie => render_pie(&mut out, spec, &palette, pad_l, top, pw, ph),
        ChartKind::Radar => render_radar(&mut out, spec, &palette, pad_l, top, pw, ph),
        ChartKind::RadialLine => render_radial_line(&mut out, spec, &palette, pad_l, top, pw, ph),
        ChartKind::ArcGauge => render_arc_gauge(&mut out, spec, &palette, pad_l, top, pw, ph),
        ChartKind::Candlestick => render_candlestick(&mut out, spec, &palette, pad_l, top, pw, ph),
        ChartKind::Sankey => render_sankey(&mut out, spec, &palette, pad_l, top, pw, ph),
    }

    if spec.show_legend {
        render_legend(&mut out, spec, &palette, w, h - 14.0);
    }

    out.push_str("</svg>\n");
    Ok(out)
}

/// Rasterizes a [`ChartSpec`] to PNG bytes at `(width_px * scale) × (height_px * scale)`.
///
/// # Errors
///
/// Returns an error if SVG generation or PNG rasterization fails.
pub fn render_chart_png(spec: &ChartSpec, scale: f32) -> Result<Vec<u8>, String> {
    let svg = render_chart_svg(spec)?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(&svg, &opt)
        .map_err(|err| format!("Invalid chart SVG: {err}"))?;
    let size = tree.size().to_int_size();
    let s = scale.clamp(1.0, 4.0);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let width = ((size.width() as f32) * s).round().max(1.0) as u32;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let height = ((size.height() as f32) * s).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "Failed allocating PNG pixmap".to_owned())?;
    let transform = resvg::tiny_skia::Transform::from_scale(s, s);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|err| format!("Failed encoding chart PNG: {err}"))
}

fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.0}", v.round())
    } else {
        format!("{v:.1}")
    }
}

fn render_cartesian(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    let cat_count = spec.categories.len().max(1);
    let mut max_val = 1.0_f64;
    if spec.stacked {
        for idx in 0..cat_count {
            let sum: f64 = spec
                .series
                .iter()
                .map(|s| s.values.get(idx).copied().unwrap_or(0.0).max(0.0))
                .sum();
            max_val = max_val.max(sum);
        }
    } else {
        for s in &spec.series {
            for &v in &s.values {
                max_val = max_val.max(v);
            }
        }
    }
    max_val *= 1.1;

    if spec.kind == ChartKind::Bar && spec.horizontal {
        render_horizontal_bars(out, spec, palette, x0, y0, pw, ph, max_val);
        return;
    }

    // Gridlines + Y ticks
    let ticks = 5usize;
    for t in 0..=ticks {
        let frac = t as f64 / ticks as f64;
        let y = y0 + ph - frac * ph;
        if spec.show_grid && t > 0 {
            let _ = writeln!(
                out,
                r#"  <line x1="{x0:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{}" stroke-width="1"/>"#,
                x0 + pw,
                palette.grid
            );
        }
        let val = max_val * frac;
        let _ = writeln!(
            out,
            r#"  <text x="{:.1}" y="{:.1}" text-anchor="end" font-size="10" fill="{}">{}</text>"#,
            x0 - 8.0,
            y + 3.5,
            palette.muted,
            format_num(val)
        );
    }

    // Axes
    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{y0:.1}" x2="{x0:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        palette.axis
    );
    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        x0 + pw,
        y0 + ph,
        palette.axis
    );

    // Axis labels
    if !spec.x_label.trim().is_empty() {
        let _ = writeln!(
            out,
            r#"  <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="11" fill="{}">{}</text>"#,
            x0 + pw / 2.0,
            y0 + ph + 34.0,
            palette.muted,
            xml_escape(spec.x_label.trim())
        );
    }
    if !spec.y_label.trim().is_empty() {
        let yc = y0 + ph / 2.0;
        let _ = writeln!(
            out,
            r#"  <text x="16" y="{yc:.1}" text-anchor="middle" font-size="11" fill="{}" transform="rotate(-90 16 {yc:.1})">{}</text>"#,
            palette.muted,
            xml_escape(spec.y_label.trim())
        );
    }

    // X labels
    let step = pw / cat_count as f64;
    for (i, cat) in spec.categories.iter().enumerate() {
        let cx = x0 + (i as f64 + 0.5) * step;
        let _ = writeln!(
            out,
            r#"  <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="{}">{}</text>"#,
            y0 + ph + 16.0,
            palette.muted,
            xml_escape(cat)
        );
    }

    match spec.kind {
        ChartKind::Bar => {
            let s_count = spec.series.len().max(1);
            let group_w = step * 0.72;
            let bar_w = if spec.stacked {
                group_w
            } else {
                (group_w / s_count as f64).max(4.0)
            };
            let mut stack_acc = vec![0.0_f64; cat_count];
            for (si, s) in spec.series.iter().enumerate() {
                let color = series_color(palette, si);
                for ci in 0..cat_count {
                    let v = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
                    let bh = (v / max_val) * ph;
                    let base = if spec.stacked { stack_acc[ci] } else { 0.0 };
                    let y = y0 + ph - base - bh;
                    let x = if spec.stacked {
                        x0 + (ci as f64 + 0.5) * step - bar_w / 2.0
                    } else {
                        x0 + (ci as f64 + 0.5) * step - group_w / 2.0 + si as f64 * bar_w
                    };
                    if spec.stacked {
                        stack_acc[ci] += bh;
                    }
                    let _ = writeln!(
                        out,
                        r#"  <rect x="{x:.1}" y="{y:.1}" width="{:.1}" height="{bh:.1}" rx="{:.1}" fill="{color}" fill-opacity="{:.2}"/>"#,
                        (bar_w - 2.0).max(2.0),
                        spec.bar_radius,
                        spec.fill_opacity.max(0.5)
                    );
                    if spec.show_values {
                        let _ = writeln!(
                            out,
                            r#"  <text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="9" fill="{}">{}</text>"#,
                            x + bar_w / 2.0,
                            (y - 4.0).max(y0 + 10.0),
                            palette.foreground,
                            format_num(v)
                        );
                    }
                }
            }
        }
        ChartKind::Line | ChartKind::Area => {
            let mut stack_acc = vec![0.0_f64; cat_count];
            for (si, s) in spec.series.iter().enumerate() {
                let color = series_color(palette, si);
                let mut pts = Vec::new();
                let mut base_pts = Vec::new();
                for ci in 0..cat_count {
                    let raw = s.values.get(ci).copied().unwrap_or(0.0);
                    let v = if spec.kind == ChartKind::Area && spec.stacked {
                        let b = stack_acc[ci];
                        stack_acc[ci] += raw.max(0.0);
                        b + raw.max(0.0)
                    } else {
                        raw
                    };
                    let px_x = x0 + (ci as f64 + 0.5) * step;
                    let px_y = y0 + ph - (v / max_val) * ph;
                    let base_y = if spec.kind == ChartKind::Area && spec.stacked {
                        y0 + ph - ((v - raw.max(0.0)) / max_val) * ph
                    } else {
                        y0 + ph
                    };
                    pts.push((px_x, px_y, raw));
                    base_pts.push((px_x, base_y));
                }
                if pts.is_empty() {
                    continue;
                }
                let line_d = build_line_path(&pts, spec.smooth, spec.step);
                if spec.kind == ChartKind::Area {
                    if spec.stacked {
                        let mut area_d = line_d.clone();
                        for &(bx, by) in base_pts.iter().rev() {
                            let _ = write!(area_d, " L {bx:.1} {by:.1}");
                        }
                        area_d.push_str(" Z");
                        let _ = writeln!(
                            out,
                            r#"  <path d="{area_d}" fill="{color}" fill-opacity="{:.2}"/>"#,
                            spec.fill_opacity.max(0.45)
                        );
                    } else {
                        let first_x = pts[0].0;
                        let last_x = pts[pts.len() - 1].0;
                        let base_y = y0 + ph;
                        let _ = writeln!(
                            out,
                            r#"  <path d="{line_d} L {last_x:.1} {base_y:.1} L {first_x:.1} {base_y:.1} Z" fill="{color}" fill-opacity="{:.2}"/>"#,
                            spec.fill_opacity
                        );
                    }
                }
                let _ = writeln!(
                    out,
                    r#"  <path d="{line_d}" fill="none" stroke="{color}" stroke-width="{:.1}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                    spec.stroke_width
                );
                for (px_x, px_y, v) in pts {
                    let _ = writeln!(
                        out,
                        r#"  <circle cx="{px_x:.1}" cy="{px_y:.1}" r="3.5" fill="{color}" stroke="{}" stroke-width="1.5"/>"#,
                        palette.background
                    );
                    if spec.show_values {
                        let _ = writeln!(
                            out,
                            r#"  <text x="{px_x:.1}" y="{:.1}" text-anchor="middle" font-size="9" fill="{}">{}</text>"#,
                            px_y - 8.0,
                            palette.foreground,
                            format_num(v)
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

fn render_horizontal_bars(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
    max_val: f64,
) {
    let cat_count = spec.categories.len().max(1);
    let ticks = 5usize;
    for t in 0..=ticks {
        let frac = t as f64 / ticks as f64;
        let x = x0 + frac * pw;
        if spec.show_grid && t > 0 {
            let _ = writeln!(
                out,
                r#"  <line x1="{x:.1}" y1="{y0:.1}" x2="{x:.1}" y2="{:.1}" stroke="{}" stroke-width="1"/>"#,
                y0 + ph,
                palette.grid
            );
        }
        let val = max_val * frac;
        let _ = writeln!(
            out,
            r#"  <text x="{x:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="{}">{}</text>"#,
            y0 + ph + 16.0,
            palette.muted,
            format_num(val)
        );
    }

    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{y0:.1}" x2="{x0:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        palette.axis
    );
    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        x0 + pw,
        y0 + ph,
        palette.axis
    );

    let step = ph / cat_count as f64;
    for (i, cat) in spec.categories.iter().enumerate() {
        let cy = y0 + (i as f64 + 0.5) * step + 3.5;
        let _ = writeln!(
            out,
            r#"  <text x="{:.1}" y="{cy:.1}" text-anchor="end" font-size="10" fill="{}">{}</text>"#,
            x0 - 8.0,
            palette.muted,
            xml_escape(cat)
        );
    }

    let s_count = spec.series.len().max(1);
    let group_h = step * 0.72;
    let bar_h = if spec.stacked {
        group_h
    } else {
        (group_h / s_count as f64).max(4.0)
    };
    let mut stack_acc = vec![0.0_f64; cat_count];
    for (si, s) in spec.series.iter().enumerate() {
        let color = series_color(palette, si);
        for ci in 0..cat_count {
            let v = s.values.get(ci).copied().unwrap_or(0.0).max(0.0);
            let bw = (v / max_val) * pw;
            let base = if spec.stacked { stack_acc[ci] } else { 0.0 };
            let x = x0 + base;
            let y = if spec.stacked {
                y0 + (ci as f64 + 0.5) * step - bar_h / 2.0
            } else {
                y0 + (ci as f64 + 0.5) * step - group_h / 2.0 + si as f64 * bar_h
            };
            if spec.stacked {
                stack_acc[ci] += bw;
            }
            let _ = writeln!(
                out,
                r#"  <rect x="{x:.1}" y="{y:.1}" width="{bw:.1}" height="{:.1}" rx="{:.1}" fill="{color}" fill-opacity="{:.2}"/>"#,
                (bar_h - 2.0).max(2.0),
                spec.bar_radius,
                spec.fill_opacity.max(0.5)
            );
            if spec.show_values {
                let _ = writeln!(
                    out,
                    r#"  <text x="{:.1}" y="{:.1}" text-anchor="start" font-size="9" fill="{}">{}</text>"#,
                    x + bw + 4.0,
                    y + bar_h / 2.0 + 3.0,
                    palette.foreground,
                    format_num(v)
                );
            }
        }
    }
}

fn build_line_path(pts: &[(f64, f64, f64)], smooth: bool, step: bool) -> String {
    let mut d = format!("M {:.1} {:.1}", pts[0].0, pts[0].1);
    if step {
        for i in 0..pts.len() - 1 {
            let (_, y0, _) = pts[i];
            let (x1, y1, _) = pts[i + 1];
            let _ = write!(d, " L {x1:.1} {y0:.1} L {x1:.1} {y1:.1}");
        }
        return d;
    }
    if !smooth || pts.len() < 3 {
        for &(x, y, _) in &pts[1..] {
            let _ = write!(d, " L {x:.1} {y:.1}");
        }
        return d;
    }
    for i in 0..pts.len() - 1 {
        let (x0, y0, _) = pts[i];
        let (x1, y1, _) = pts[i + 1];
        let mx = (x0 + x1) / 2.0;
        let _ = write!(d, " C {mx:.1} {y0:.1}, {mx:.1} {y1:.1}, {x1:.1} {y1:.1}");
    }
    d
}

fn render_radial_line(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    let n = spec.categories.len().max(3);
    let cx = x0 + pw / 2.0;
    let cy = y0 + ph / 2.0;
    let r = (pw.min(ph) / 2.0) * 0.78;
    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(1.0_f64, f64::max)
        * 1.1;

    for ring in 1..=4 {
        let rr = r * (ring as f64 / 4.0);
        let _ = writeln!(
            out,
            r#"  <circle cx="{cx:.1}" cy="{cy:.1}" r="{rr:.1}" fill="none" stroke="{}" stroke-width="1"/>"#,
            palette.grid
        );
    }

    for (i, cat) in spec.categories.iter().enumerate() {
        let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
        let ax = cx + r * a.cos();
        let ay = cy + r * a.sin();
        let _ = writeln!(
            out,
            r#"  <line x1="{cx:.1}" y1="{cy:.1}" x2="{ax:.1}" y2="{ay:.1}" stroke="{}" stroke-width="1"/>"#,
            palette.axis
        );
        let lx = cx + (r + 16.0) * a.cos();
        let ly = cy + (r + 16.0) * a.sin();
        let _ = writeln!(
            out,
            r#"  <text x="{lx:.1}" y="{ly:.1}" text-anchor="middle" font-size="10" fill="{}">{}</text>"#,
            palette.muted,
            xml_escape(cat)
        );
    }

    for (si, s) in spec.series.iter().enumerate() {
        let color = series_color(palette, si);
        let mut pts = Vec::new();
        for i in 0..n {
            let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let frac = (v / max_val).clamp(0.0, 1.0);
            let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
            pts.push((cx + r * frac * a.cos(), cy + r * frac * a.sin(), v));
        }
        if pts.is_empty() {
            continue;
        }
        let mut d = format!("M {:.1} {:.1}", pts[0].0, pts[0].1);
        for &(px_x, px_y, _) in &pts[1..] {
            let _ = write!(d, " L {px_x:.1} {px_y:.1}");
        }
        d.push_str(" Z");
        let _ = writeln!(
            out,
            r#"  <path d="{d}" fill="{color}" fill-opacity="{:.2}" stroke="{color}" stroke-width="{:.1}"/>"#,
            spec.fill_opacity.min(0.45),
            spec.stroke_width
        );
        for (px_x, px_y, v) in pts {
            let _ = writeln!(
                out,
                r#"  <circle cx="{px_x:.1}" cy="{px_y:.1}" r="3.5" fill="{color}" stroke="{}" stroke-width="1.5"/>"#,
                palette.background
            );
            if spec.show_values {
                let _ = writeln!(
                    out,
                    r#"  <text x="{px_x:.1}" y="{:.1}" text-anchor="middle" font-size="9" fill="{}">{}</text>"#,
                    px_y - 7.0,
                    palette.foreground,
                    format_num(v)
                );
            }
        }
    }
}

fn render_arc_gauge(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    let cx = x0 + pw / 2.0;
    let cy = y0 + ph * 0.56;
    let max_r = (pw.min(ph) * 0.44).max(32.0);
    let ring_count = spec
        .series
        .first()
        .map(|s| s.values.len().min(6))
        .unwrap_or(0)
        .max(1);
    let max_val = spec
        .series
        .first()
        .map(|s| s.values.iter().copied().fold(100.0_f64, f64::max))
        .unwrap_or(100.0)
        .max(1.0);
    let gap = 4.0;
    let band_w = ((max_r * 0.72) / ring_count as f64).max(8.0);
    let start_angle = -PI * 1.15;
    let full_sweep = PI * 1.3;

    for i in 0..ring_count {
        let outer_r = max_r - i as f64 * (band_w + gap * 0.5);
        let inner_r = (outer_r - band_w + gap).max(8.0);
        if outer_r <= inner_r {
            break;
        }
        let val = spec
            .series
            .first()
            .and_then(|s| s.values.get(i).copied())
            .unwrap_or(0.0)
            .max(0.0);
        let frac = (val / max_val).clamp(0.05, 1.0);
        let end_bg = start_angle + full_sweep;
        let end_val = start_angle + full_sweep * frac;
        let color = series_color(palette, i);

        // Background track
        let large_bg = i32::from(full_sweep > PI);
        let _ = writeln!(
            out,
            r#"  <path d="M {:.1} {:.1} A {outer_r:.1} {outer_r:.1} 0 {large_bg} 1 {:.1} {:.1} L {:.1} {:.1} A {inner_r:.1} {inner_r:.1} 0 {large_bg} 0 {:.1} {:.1} Z" fill="{}" fill-opacity="0.35"/>"#,
            cx + outer_r * start_angle.cos(),
            cy + outer_r * start_angle.sin(),
            cx + outer_r * end_bg.cos(),
            cy + outer_r * end_bg.sin(),
            cx + inner_r * end_bg.cos(),
            cy + inner_r * end_bg.sin(),
            cx + inner_r * start_angle.cos(),
            cy + inner_r * start_angle.sin(),
            palette.grid
        );

        // Value arc
        let large_val = i32::from((full_sweep * frac) > PI);
        let _ = writeln!(
            out,
            r#"  <path d="M {:.1} {:.1} A {outer_r:.1} {outer_r:.1} 0 {large_val} 1 {:.1} {:.1} L {:.1} {:.1} A {inner_r:.1} {inner_r:.1} 0 {large_val} 0 {:.1} {:.1} Z" fill="{color}"/>"#,
            cx + outer_r * start_angle.cos(),
            cy + outer_r * start_angle.sin(),
            cx + outer_r * end_val.cos(),
            cy + outer_r * end_val.sin(),
            cx + inner_r * end_val.cos(),
            cy + inner_r * end_val.sin(),
            cx + inner_r * start_angle.cos(),
            cy + inner_r * start_angle.sin(),
        );
    }
}

fn render_pie(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    let cx = x0 + pw / 2.0;
    let cy = y0 + ph / 2.0;
    let r = (pw.min(ph) / 2.0) * 0.84;
    let inner_r = if spec.donut { r * 0.54 } else { 0.0 };
    let vals: Vec<f64> = spec
        .series
        .first()
        .map(|s| s.values.iter().map(|v| v.max(0.0)).collect())
        .unwrap_or_default();
    let total: f64 = vals.iter().sum();
    if total <= 0.0 {
        return;
    }

    let mut angle = -PI / 2.0;
    for (i, &val) in vals.iter().enumerate() {
        let sweep = (val / total) * 2.0 * PI;
        let end = angle + sweep;
        let large = i32::from(sweep > PI);
        let x1 = cx + r * angle.cos();
        let y1 = cy + r * angle.sin();
        let x2 = cx + r * end.cos();
        let y2 = cy + r * end.sin();
        let color = series_color(palette, i);
        if inner_r > 0.0 {
            let ix1 = cx + inner_r * end.cos();
            let iy1 = cy + inner_r * end.sin();
            let ix2 = cx + inner_r * angle.cos();
            let iy2 = cy + inner_r * angle.sin();
            let _ = writeln!(
                out,
                r#"  <path d="M {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 {large} 1 {x2:.1} {y2:.1} L {ix1:.1} {iy1:.1} A {inner_r:.1} {inner_r:.1} 0 {large} 0 {ix2:.1} {iy2:.1} Z" fill="{color}" stroke="{}" stroke-width="1.5"/>"#,
                palette.background
            );
        } else {
            let _ = writeln!(
                out,
                r#"  <path d="M {cx:.1} {cy:.1} L {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 {large} 1 {x2:.1} {y2:.1} Z" fill="{color}" stroke="{}" stroke-width="1.5"/>"#,
                palette.background
            );
        }
        if spec.show_values {
            let mid = angle + sweep / 2.0;
            let lr = if inner_r > 0.0 { (r + inner_r) / 2.0 } else { r * 0.65 };
            let lx = cx + lr * mid.cos();
            let ly = cy + lr * mid.sin();
            let _ = writeln!(
                out,
                r#"  <text x="{lx:.1}" y="{ly:.1}" text-anchor="middle" font-size="10" font-weight="600" fill="{}">{}</text>"#,
                palette.background,
                format_num(val)
            );
        }
        angle = end;
    }
}

fn render_radar(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    let n = spec.categories.len().max(3);
    let cx = x0 + pw / 2.0;
    let cy = y0 + ph / 2.0;
    let r = (pw.min(ph) / 2.0) * 0.78;
    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(1.0_f64, f64::max)
        * 1.1;

    for ring in 1..=4 {
        let rr = r * (ring as f64 / 4.0);
        let mut pts = Vec::new();
        for i in 0..n {
            let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
            pts.push(format!("{:.1},{:.1}", cx + rr * a.cos(), cy + rr * a.sin()));
        }
        let _ = writeln!(
            out,
            r#"  <polygon points="{}" fill="none" stroke="{}" stroke-width="1"/>"#,
            pts.join(" "),
            palette.grid
        );
    }

    for (i, cat) in spec.categories.iter().enumerate() {
        let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
        let ax = cx + r * a.cos();
        let ay = cy + r * a.sin();
        let _ = writeln!(
            out,
            r#"  <line x1="{cx:.1}" y1="{cy:.1}" x2="{ax:.1}" y2="{ay:.1}" stroke="{}" stroke-width="1"/>"#,
            palette.axis
        );
        let lx = cx + (r + 16.0) * a.cos();
        let ly = cy + (r + 16.0) * a.sin();
        let _ = writeln!(
            out,
            r#"  <text x="{lx:.1}" y="{ly:.1}" text-anchor="middle" font-size="10" fill="{}">{}</text>"#,
            palette.muted,
            xml_escape(cat)
        );
    }

    for (si, s) in spec.series.iter().enumerate() {
        let color = series_color(palette, si);
        let mut pts = Vec::new();
        for i in 0..n {
            let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let frac = (v / max_val).clamp(0.0, 1.0);
            let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
            pts.push(format!(
                "{:.1},{:.1}",
                cx + r * frac * a.cos(),
                cy + r * frac * a.sin()
            ));
        }
        let _ = writeln!(
            out,
            r#"  <polygon points="{}" fill="{color}" fill-opacity="{:.2}" stroke="{color}" stroke-width="{:.1}"/>"#,
            pts.join(" "),
            spec.fill_opacity,
            spec.stroke_width
        );
    }
}

fn render_candlestick(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    if spec.candles.is_empty() {
        return;
    }
    let min_v = spec
        .candles
        .iter()
        .map(|c| c.low)
        .fold(f64::INFINITY, f64::min);
    let max_v = spec
        .candles
        .iter()
        .map(|c| c.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (max_v - min_v).max(1.0);
    let lo = min_v - span * 0.08;
    let hi = max_v + span * 0.08;
    let range = hi - lo;

    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{y0:.1}" x2="{x0:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        palette.axis
    );
    let _ = writeln!(
        out,
        r#"  <line x1="{x0:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        y0 + ph,
        x0 + pw,
        y0 + ph,
        palette.axis
    );

    let step = pw / spec.candles.len() as f64;
    let body_w = (step * 0.5).clamp(6.0, 28.0);
    for (i, c) in spec.candles.iter().enumerate() {
        let cx = x0 + (i as f64 + 0.5) * step;
        let y_high = y0 + ph - ((c.high - lo) / range) * ph;
        let y_low = y0 + ph - ((c.low - lo) / range) * ph;
        let y_open = y0 + ph - ((c.open - lo) / range) * ph;
        let y_close = y0 + ph - ((c.close - lo) / range) * ph;
        let color = if c.close >= c.open {
            &palette.bullish
        } else {
            &palette.bearish
        };
        let top = y_open.min(y_close);
        let bh = (y_open - y_close).abs().max(2.0);
        let _ = writeln!(
            out,
            r#"  <line x1="{cx:.1}" y1="{y_high:.1}" x2="{cx:.1}" y2="{y_low:.1}" stroke="{color}" stroke-width="1.6"/>"#
        );
        let _ = writeln!(
            out,
            r#"  <rect x="{:.1}" y="{top:.1}" width="{body_w:.1}" height="{bh:.1}" rx="2" fill="{color}"/>"#,
            cx - body_w / 2.0
        );
        let _ = writeln!(
            out,
            r#"  <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-size="10" fill="{}">{}</text>"#,
            y0 + ph + 16.0,
            palette.muted,
            xml_escape(&c.label)
        );
    }
}

fn render_sankey(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    x0: f64,
    y0: f64,
    pw: f64,
    ph: f64,
) {
    if spec.sankey_links.is_empty() {
        return;
    }
    let mut depth: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for link in &spec.sankey_links {
        if !order.contains(&link.source) {
            order.push(link.source.clone());
        }
        if !order.contains(&link.target) {
            order.push(link.target.clone());
        }
        let sd = *depth.get(&link.source).unwrap_or(&0);
        let td = depth.get(&link.target).copied().unwrap_or(0);
        depth.insert(link.target.clone(), td.max(sd + 1));
        depth.entry(link.source.clone()).or_insert(sd);
    }
    let max_col = depth.values().copied().max().unwrap_or(0).max(1);
    let mut cols: Vec<Vec<String>> = vec![Vec::new(); max_col + 1];
    for name in order {
        let c = depth.get(&name).copied().unwrap_or(0);
        cols[c].push(name);
    }

    let mut pos: HashMap<String, (f64, f64, f64)> = HashMap::new();
    let node_w = 14.0;
    let col_step = (pw - node_w) / max_col as f64;
    for (ci, col) in cols.iter().enumerate() {
        let nx = x0 + ci as f64 * col_step;
        let slot_h = ph / col.len().max(1) as f64;
        for (ni, name) in col.iter().enumerate() {
            let nh = (slot_h * 0.58).max(18.0);
            let ny = y0 + ni as f64 * slot_h + (slot_h - nh) / 2.0;
            pos.insert(name.clone(), (nx, ny, nh));
        }
    }

    for (li, link) in spec.sankey_links.iter().enumerate() {
        if let (Some(&(sx, sy, sh)), Some(&(tx, ty, th))) =
            (pos.get(&link.source), pos.get(&link.target))
        {
            let x1 = sx + node_w;
            let y1 = sy + sh / 2.0;
            let x2 = tx;
            let y2 = ty + th / 2.0;
            let mx = (x1 + x2) / 2.0;
            let stroke_w = (link.value / 4.0).clamp(2.0, 20.0);
            let color = series_color(palette, li);
            let _ = writeln!(
                out,
                r#"  <path d="M {x1:.1} {y1:.1} C {mx:.1} {y1:.1}, {mx:.1} {y2:.1}, {x2:.1} {y2:.1}" fill="none" stroke="{color}" stroke-width="{stroke_w:.1}" stroke-opacity="0.4"/>"#
            );
        }
    }

    for (ni, (name, (nx, ny, nh))) in pos.iter().enumerate() {
        let color = series_color(palette, ni);
        let _ = writeln!(
            out,
            r#"  <rect x="{nx:.1}" y="{ny:.1}" width="{node_w:.1}" height="{nh:.1}" rx="3" fill="{color}"/>"#
        );
        let _ = writeln!(
            out,
            r#"  <text x="{:.1}" y="{:.1}" font-size="11" fill="{}">{}</text>"#,
            nx + node_w + 6.0,
            ny + nh / 2.0 + 4.0,
            palette.foreground,
            xml_escape(name)
        );
    }
}

fn render_legend(
    out: &mut String,
    spec: &ChartSpec,
    palette: &ChartPalette,
    w: f64,
    y: f64,
) {
    let items: Vec<(String, &str)> = match spec.kind {
        ChartKind::Pie | ChartKind::ArcGauge => spec
            .categories
            .iter()
            .enumerate()
            .map(|(i, c)| (c.clone(), series_color(palette, i)))
            .collect(),
        ChartKind::Candlestick => vec![
            ("Bullish".to_owned(), palette.bullish.as_str()),
            ("Bearish".to_owned(), palette.bearish.as_str()),
        ],
        ChartKind::Sankey => Vec::new(),
        _ => spec
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.clone(), series_color(palette, i)))
            .collect(),
    };
    if items.is_empty() {
        return;
    }
    let total_w = items.len() as f64 * 96.0;
    let mut x = ((w - total_w) / 2.0).max(24.0);
    for (label, color) in items {
        let _ = writeln!(
            out,
            r#"  <rect x="{x:.1}" y="{:.1}" width="10" height="10" rx="2" fill="{color}"/>"#,
            y - 9.0
        );
        let _ = writeln!(
            out,
            r#"  <text x="{:.1}" y="{y:.1}" font-size="11" fill="{}">{}</text>"#,
            x + 14.0,
            palette.foreground,
            xml_escape(&label)
        );
        x += 96.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_chart_kinds_to_svg_and_png_with_custom_theme() {
        for kind in ChartKind::ALL {
            let mut spec = ChartSpec::sample(kind);
            spec.theme = super::super::model::ChartThemePreset::DarkStudio;
            spec.width_px = 400;
            spec.height_px = 260;
            let svg = render_chart_svg(&spec).unwrap();
            assert!(svg.contains("<svg"));
            assert!(svg.contains(r#"width="400""#));
            let png = render_chart_png(&spec, 2.0).unwrap();
            assert!(png.starts_with(b"\x89PNG"));
        }
    }
}
