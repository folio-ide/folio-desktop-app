//! Offline data-driven SVG chart generator for ```` ```chart ```` Markdown blocks.

use std::fmt::Write as _;

/// Supported chart types for inline ```` ```chart ```` blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartKind {
    #[default]
    Bar,
    Line,
    Pie,
}

/// Parsed inline chart specification.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSpec {
    pub kind: ChartKind,
    pub title: Option<String>,
    pub series: Vec<(String, f64)>,
}

const PALETTE: &[&str] = &[
    "#2563EB", "#0D9488", "#D97706", "#DC2626", "#7C3AED", "#059669", "#DB2777",
];

/// Parses a ```` ```chart ```` block body (`type:`, `title:`, and `Label: value` / `Label, value` rows).
#[must_use]
pub fn parse_chart_spec(body: &str) -> ChartSpec {
    let mut kind = ChartKind::Bar;
    let mut title = None;
    let mut series = Vec::new();

    for raw_line in body.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.eq_ignore_ascii_case("data:") {
            continue;
        }
        let cleaned = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim();
        if let Some(rest) = cleaned.strip_prefix("type:") {
            match rest.trim().to_ascii_lowercase().as_str() {
                "line" => kind = ChartKind::Line,
                "pie" => kind = ChartKind::Pie,
                _ => kind = ChartKind::Bar,
            }
            continue;
        }
        if let Some(rest) = cleaned.strip_prefix("title:") {
            let t = rest.trim().trim_matches('"').trim_matches('\'');
            if !t.is_empty() {
                title = Some(t.to_owned());
            }
            continue;
        }

        let pair = cleaned
            .split_once(':')
            .or_else(|| cleaned.split_once(','))
            .or_else(|| cleaned.split_once(';'));
        if let Some((lbl, val_str)) = pair
            && let Ok(val) = val_str.trim().replace(',', ".").parse::<f64>()
            && val.is_finite()
        {
            series.push((lbl.trim().trim_matches('"').to_owned(), val));
        }
    }

    ChartSpec {
        kind,
        title,
        series,
    }
}

/// Renders a [`ChartSpec`] to an offline SVG string.
#[must_use]
pub fn render_chart_svg(spec: &ChartSpec) -> String {
    let w = 520.0_f64;
    let h = 280.0_f64;
    let mut svg = String::with_capacity(2048);
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">"
    );
    svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\" rx=\"6\"/>\n");

    let top_pad = if let Some(title) = spec.title.as_deref() {
        let safe_title = escape_xml(title);
        let _ = writeln!(
            svg,
            "<text x=\"260\" y=\"24\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"13\" font-weight=\"600\" fill=\"#18181B\">{safe_title}</text>"
        );
        42.0
    } else {
        20.0
    };

    if spec.series.is_empty() {
        svg.push_str("</svg>");
        return svg;
    }

    match spec.kind {
        ChartKind::Bar => draw_bar_chart(&mut svg, &spec.series, w, h, top_pad),
        ChartKind::Line => draw_line_chart(&mut svg, &spec.series, w, h, top_pad),
        ChartKind::Pie => draw_pie_chart(&mut svg, &spec.series, w, h, top_pad),
    }

    svg.push_str("</svg>");
    svg
}

fn draw_bar_chart(svg: &mut String, series: &[(String, f64)], w: f64, h: f64, top: f64) {
    let left = 54.0;
    let right = w - 20.0;
    let bottom = h - 38.0;
    let plot_w = right - left;
    let plot_h = (bottom - top).max(20.0);
    let max_val = series
        .iter()
        .map(|(_, v)| v.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);

    draw_axes(svg, left, top, right, bottom, max_val);

    let n = series.len() as f64;
    let slot = plot_w / n;
    let bar_w = (slot * 0.58).clamp(12.0, 52.0);
    for (i, (label, val)) in series.iter().enumerate() {
        let bh = (val.max(0.0) / max_val) * plot_h;
        let x = left + (i as f64) * slot + (slot - bar_w) / 2.0;
        let y = bottom - bh;
        let color = PALETTE[i % PALETTE.len()];
        let _ = writeln!(
            svg,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bar_w:.1}\" height=\"{bh:.1}\" fill=\"{color}\" rx=\"3\"/>"
        );
        let cx = x + bar_w / 2.0;
        let safe_lbl = escape_xml(label);
        let _ = writeln!(
            svg,
            "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"10\" fill=\"#52525B\">{safe_lbl}</text>",
            bottom + 15.0
        );
        let _ = writeln!(
            svg,
            "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"9.5\" fill=\"#18181B\">{val}</text>",
            (y - 5.0).max(top + 10.0)
        );
    }
}

fn draw_line_chart(svg: &mut String, series: &[(String, f64)], w: f64, h: f64, top: f64) {
    let left = 54.0;
    let right = w - 24.0;
    let bottom = h - 38.0;
    let plot_w = right - left;
    let plot_h = (bottom - top).max(20.0);
    let max_val = series
        .iter()
        .map(|(_, v)| v.abs())
        .fold(0.0_f64, f64::max)
        .max(1.0);

    draw_axes(svg, left, top, right, bottom, max_val);

    let denom = (series.len().saturating_sub(1)).max(1) as f64;
    let mut pts = Vec::with_capacity(series.len());
    for (i, (label, val)) in series.iter().enumerate() {
        let x = left + ((i as f64) / denom) * plot_w;
        let y = bottom - (val.max(0.0) / max_val) * plot_h;
        pts.push((x, y, label.as_str(), *val));
    }

    let poly: String = pts
        .iter()
        .map(|(x, y, _, _)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let _ = writeln!(
        svg,
        "<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\" points=\"{poly}\"/>",
        PALETTE[0]
    );

    for (x, y, label, val) in pts {
        let _ = writeln!(
            svg,
            "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"3.8\" fill=\"{}\" stroke=\"#FFFFFF\" stroke-width=\"1.2\"/>",
            PALETTE[0]
        );
        let safe_lbl = escape_xml(label);
        let _ = writeln!(
            svg,
            "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"10\" fill=\"#52525B\">{safe_lbl}</text>",
            bottom + 15.0
        );
        let _ = writeln!(
            svg,
            "<text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"9.5\" fill=\"#18181B\">{val}</text>",
            (y - 8.0).max(top + 10.0)
        );
    }
}

fn draw_pie_chart(svg: &mut String, series: &[(String, f64)], _w: f64, h: f64, top: f64) {
    let total: f64 = series.iter().map(|(_, v)| v.max(0.0)).sum::<f64>().max(1e-9);
    let r = ((h - top - 24.0) * 0.44).clamp(40.0, 92.0);
    let cx = 165.0;
    let cy = top + (h - top) / 2.0 - 4.0;
    let mut angle = -std::f64::consts::FRAC_PI_2;

    for (i, (label, val)) in series.iter().enumerate() {
        let frac = val.max(0.0) / total;
        let sweep = frac * std::f64::consts::TAU;
        let x1 = cx + r * angle.cos();
        let y1 = cy + r * angle.sin();
        let next_angle = angle + sweep;
        let x2 = cx + r * next_angle.cos();
        let y2 = cy + r * next_angle.sin();
        let large = i32::from(sweep > std::f64::consts::PI);
        let color = PALETTE[i % PALETTE.len()];
        let _ = writeln!(
            svg,
            "<path d=\"M {cx:.1} {cy:.1} L {x1:.1} {y1:.1} A {r:.1} {r:.1} 0 {large} 1 {x2:.1} {y2:.1} Z\" fill=\"{color}\" stroke=\"#FFFFFF\" stroke-width=\"1.2\"/>"
        );
        angle = next_angle;

        let ly = top + 14.0 + (i as f64) * 20.0;
        let lx = 315.0;
        let safe_lbl = escape_xml(label);
        let _ = writeln!(
            svg,
            "<rect x=\"{lx}\" y=\"{:.1}\" width=\"10\" height=\"10\" rx=\"2\" fill=\"{color}\"/>",
            ly - 9.0
        );
        let _ = writeln!(
            svg,
            "<text x=\"{:.1}\" y=\"{ly:.1}\" font-family=\"sans-serif\" font-size=\"10.5\" fill=\"#27272A\">{safe_lbl} ({val})</text>",
            lx + 16.0
        );
    }
}

fn draw_axes(svg: &mut String, left: f64, top: f64, right: f64, bottom: f64, max_val: f64) {
    let mid_y = (top + bottom) / 2.0;
    let _ = writeln!(
        svg,
        "<line x1=\"{left}\" y1=\"{mid_y:.1}\" x2=\"{right}\" y2=\"{mid_y:.1}\" stroke=\"#E4E4E7\" stroke-dasharray=\"3,3\"/>"
    );
    let _ = writeln!(
        svg,
        "<line x1=\"{left}\" y1=\"{top}\" x2=\"{left}\" y2=\"{bottom}\" stroke=\"#A1A1AA\"/>"
    );
    let _ = writeln!(
        svg,
        "<line x1=\"{left}\" y1=\"{bottom}\" x2=\"{right}\" y2=\"{bottom}\" stroke=\"#A1A1AA\"/>"
    );
    let _ = writeln!(
        svg,
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-family=\"sans-serif\" font-size=\"9.5\" fill=\"#71717A\">{max_val:.0}</text>",
        left - 6.0,
        top + 4.0
    );
    let _ = writeln!(
        svg,
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-family=\"sans-serif\" font-size=\"9.5\" fill=\"#71717A\">0</text>",
        left - 6.0,
        bottom + 3.0
    );
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Renders a ```` ```chart ```` block into Typst `#align(center)[#image(bytes(...))]`.
#[must_use]
pub fn render_typst_chart(body: &str) -> String {
    let spec = parse_chart_spec(body);
    let svg = render_chart_svg(&spec);
    let escaped = svg.replace('\\', "\\\\").replace('"', "\\\"");
    format!("#align(center)[#image(bytes(\"{escaped}\"), width: 88%)]\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chart_and_renders_svg() {
        let raw = "type: bar\ntitle: CO2 por aula\ndata:\n  Norte: 1480\n  Centro: 1620\n  Sur: 1390\n";
        let spec = parse_chart_spec(raw);
        assert_eq!(spec.kind, ChartKind::Bar);
        assert_eq!(spec.title.as_deref(), Some("CO2 por aula"));
        assert_eq!(spec.series.len(), 3);
        let svg = render_chart_svg(&spec);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("CO2 por aula"));
        assert!(svg.contains("Norte"));
    }
}
