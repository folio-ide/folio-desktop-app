//! Procedural pixel-wave animation for the Folio wordmark in Home.
//!
//! Single-source-of-truth: parses all 1,106 rounded-square pixel subpaths directly
//! from `assets/icons/brand/animation/Vector-1.svg` once via [`OnceLock`], classifies
//! the 21 sparkle pixels inside the letter `o`, and animates them at native refresh
//! rate (`60-120 FPS`) using GPUI `canvas` + `paint_quad`.

use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::Duration;

use gpui_kit::base::motion::{Easing, Presence, Transition};
use gpui_kit::gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, IntoElement as _, Pixels, Styled as _, Window,
    canvas, point, px, quad, size,
};

/// Embedded final «Folio» pixel wordmark (`443×132`, 1,106 rounded-square subpaths).
const LOGO_SVG: &str =
    include_str!("../../../../assets/icons/brand/animation/Vector-1.svg");

/// Native aspect ratio of `LOGO_SVG` (`width / height`).
pub(crate) const LOGO_ASPECT_RATIO: f32 = 443.0 / 132.0;

const VIEWBOX_W: f32 = 443.0;
const VIEWBOX_H: f32 = 132.0;

/// Normalized interior of the letter `o` where the 21 sparkle pixels reside.
const SPARKLE_X_MIN: f32 = 212.0 / VIEWBOX_W;
const SPARKLE_X_MAX: f32 = 240.0 / VIEWBOX_W;
const SPARKLE_Y_MIN: f32 = 66.0 / VIEWBOX_H;
const SPARKLE_Y_MAX: f32 = 112.0 / VIEWBOX_H;

/// Single parsed pixel from `LOGO_SVG` in normalized `0.0..=1.0` coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LogoPixel {
    /// Center X in `0.0..=1.0`.
    pub cx: f32,
    /// Center Y in `0.0..=1.0`.
    pub cy: f32,
    /// Width normalized to `VIEWBOX_W`.
    pub w: f32,
    /// Height normalized to `VIEWBOX_H`.
    pub h: f32,
    /// Deterministic pseudo-random seed in `0.0..=1.0` for organic wave dispersion.
    pub seed: f32,
    /// True for the 21 sparkle pixels inside the letter `o`.
    pub is_sparkle: bool,
}

fn deterministic_seed(index: usize, cx: f32, cy: f32) -> f32 {
    let x_bits = (cx * 1000.0) as u32;
    let y_bits = (cy * 1000.0) as u32;
    let mut h = (index as u32).wrapping_mul(0x9E37_79B9) ^ x_bits.wrapping_mul(0x85EB_CA6B) ^ y_bits.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

fn is_sparkle_pixel(cx: f32, cy: f32) -> bool {
    (SPARKLE_X_MIN..=SPARKLE_X_MAX).contains(&cx) && (SPARKLE_Y_MIN..=SPARKLE_Y_MAX).contains(&cy)
}

fn parse_f32_token(bytes: &[u8], i: &mut usize) -> Option<f32> {
    while *i < bytes.len() && (bytes[*i].is_ascii_whitespace() || bytes[*i] == b',') {
        *i += 1;
    }
    let start = *i;
    if *i < bytes.len() && (bytes[*i] == b'-' || bytes[*i] == b'+') {
        *i += 1;
    }
    let mut has_digit = false;
    while *i < bytes.len() && bytes[*i].is_ascii_digit() {
        *i += 1;
        has_digit = true;
    }
    if *i < bytes.len() && bytes[*i] == b'.' {
        *i += 1;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() {
            *i += 1;
            has_digit = true;
        }
    }
    if !has_digit {
        *i = start;
        return None;
    }
    std::str::from_utf8(&bytes[start..*i]).ok()?.parse().ok()
}

fn push_pixel(
    out: &mut Vec<LogoPixel>,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) {
    if !min_x.is_finite() || !min_y.is_finite() || max_x <= min_x || max_y <= min_y {
        return;
    }
    let cx = ((min_x + max_x) * 0.5) / VIEWBOX_W;
    let cy = ((min_y + max_y) * 0.5) / VIEWBOX_H;
    let w = (max_x - min_x) / VIEWBOX_W;
    let h = (max_y - min_y) / VIEWBOX_H;
    let seed = deterministic_seed(out.len(), cx, cy);
    let is_sparkle = is_sparkle_pixel(cx, cy);
    out.push(LogoPixel {
        cx,
        cy,
        w,
        h,
        seed,
        is_sparkle,
    });
}

/// Parses every rounded-square subpath in `svg_src` into normalized [`LogoPixel`] entries.
pub(crate) fn parse_logo_pixels(svg_src: &str) -> Vec<LogoPixel> {
    let Some(start) = svg_src.find("d=\"") else {
        return Vec::new();
    };
    let rest = &svg_src[start + 3..];
    let Some(end) = rest.find('"') else {
        return Vec::new();
    };
    let bytes = rest[..end].as_bytes();

    let mut out = Vec::with_capacity(1120);
    let mut i = 0;
    let mut cmd = b'M';
    let mut has_bounds = false;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);

    let expand = |x: f32, y: f32, mn_x: &mut f32, mn_y: &mut f32, mx_x: &mut f32, mx_y: &mut f32, hb: &mut bool| {
        if !*hb {
            *mn_x = x;
            *mx_x = x;
            *mn_y = y;
            *mx_y = y;
            *hb = true;
        } else {
            *mn_x = mn_x.min(x);
            *mx_x = mx_x.max(x);
            *mn_y = mn_y.min(y);
            *mx_y = mx_y.max(y);
        }
    };

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
            if cmd == b'M' {
                if has_bounds {
                    push_pixel(&mut out, min_x, min_y, max_x, max_y);
                    has_bounds = false;
                }
                if let (Some(x), Some(y)) = (parse_f32_token(bytes, &mut i), parse_f32_token(bytes, &mut i)) {
                    expand(x, y, &mut min_x, &mut min_y, &mut max_x, &mut max_y, &mut has_bounds);
                }
            }
            continue;
        }
        match cmd {
            b'H' => {
                if let Some(x) = parse_f32_token(bytes, &mut i) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
            b'V' => {
                if let Some(y) = parse_f32_token(bytes, &mut i) {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
            b'C' => {
                let Some(x1) = parse_f32_token(bytes, &mut i) else { break };
                let Some(y1) = parse_f32_token(bytes, &mut i) else { break };
                let Some(x2) = parse_f32_token(bytes, &mut i) else { break };
                let Some(y2) = parse_f32_token(bytes, &mut i) else { break };
                let Some(x) = parse_f32_token(bytes, &mut i) else { break };
                let Some(y) = parse_f32_token(bytes, &mut i) else { break };
                expand(x1, y1, &mut min_x, &mut min_y, &mut max_x, &mut max_y, &mut has_bounds);
                expand(x2, y2, &mut min_x, &mut min_y, &mut max_x, &mut max_y, &mut has_bounds);
                expand(x, y, &mut min_x, &mut min_y, &mut max_x, &mut max_y, &mut has_bounds);
            }
            b'L' => {
                if let (Some(x), Some(y)) = (parse_f32_token(bytes, &mut i), parse_f32_token(bytes, &mut i)) {
                    expand(x, y, &mut min_x, &mut min_y, &mut max_x, &mut max_y, &mut has_bounds);
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    if has_bounds {
        push_pixel(&mut out, min_x, min_y, max_x, max_y);
    }
    out
}

/// Cached parsed pixels for the «Folio» wordmark.
pub(crate) fn logo_pixels() -> &'static [LogoPixel] {
    static CACHE: OnceLock<Vec<LogoPixel>> = OnceLock::new();
    CACHE.get_or_init(|| parse_logo_pixels(LOGO_SVG)).as_slice()
}

/// Renders the animated «Folio» pixel-wave wordmark directly on a GPUI `canvas`.
///
/// Plays once per mount (`0.0 → 1.0 s`) using [`Presence`], stops requesting frames
/// once complete, and honors `reduce_motion` automatically.
pub(crate) fn render_home_pixel_logo(
    id: impl Into<ElementId>,
    width_px: f32,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let height_px = width_px / LOGO_ASPECT_RATIO;
    let sample = Presence::new(id.into(), true)
        .transition(Transition::new(Duration::from_millis(1000)).easing(Easing::Linear))
        .sample(window, cx);
    let t = sample.progress.clamp(0.0, 1.0);
    if t >= 1.0 {
        return gpui_kit::svg()
            .path(crate::icons::FolioIcon::BrandWordmarkFinal.asset_path())
            .w(px(width_px))
            .h(px(height_px))
            .text_color(color)
            .into_any_element();
    }
    let pixels = logo_pixels();

    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let ox = bounds.origin.x.as_f32();
            let oy = bounds.origin.y.as_f32();
            let bw = bounds.size.width.as_f32();
            let bh = bounds.size.height.as_f32();

            for p in pixels {
                let (px_x, px_y, scale, alpha) = if p.is_sparkle {
                    if t >= 1.0 {
                        (p.cx * bw, p.cy * bh, 1.0, 1.0)
                    } else {
                        let u = ((t - 0.68) / 0.28).clamp(0.0, 1.0);
                        if u <= 0.001 {
                            continue;
                        }
                        let pop = if u < 0.65 {
                            0.35 + 0.90 * (u / 0.65)
                        } else {
                            1.25 - 0.25 * ((u - 0.65) / 0.35)
                        };
                        (p.cx * bw, p.cy * bh, pop, u)
                    }
                } else if t >= 1.0 {
                    (p.cx * bw, p.cy * bh, 1.0, 1.0)
                } else {
                    let start = p.cx * 0.28 + p.seed * 0.08;
                    let span = 0.34;
                    if t <= start {
                        continue;
                    }
                    let u = ((t - start) / span).clamp(0.0, 1.0);
                    let inv = 1.0 - u;
                    let ease = 1.0 - inv * inv * inv;
                    let rem = 1.0 - ease;
                    let dx = -rem * (0.28 + 0.16 * p.seed) * bw;
                    let wave = (p.seed * TAU + t * 14.0).sin() * 0.14 * bh;
                    let scatter_y = (p.seed - 0.5) * 0.24 * bh;
                    let dy = rem * (wave + scatter_y);
                    let alpha = 0.22 + 0.78 * ease;
                    let sc = 0.62 + 0.38 * ease;
                    (p.cx * bw + dx, p.cy * bh + dy, sc, alpha)
                };

                let w = (p.w * bw * scale).max(0.35);
                let h = (p.h * bh * scale).max(0.35);
                let mut fill = color;
                fill.a *= alpha;
                let radius = (w.min(h) * 0.24).max(0.4);
                window.paint_quad(quad(
                    Bounds::new(point(px(ox + px_x - w * 0.5), px(oy + px_y - h * 0.5)), size(px(w), px(h))),
                    radius,
                    fill,
                    px(0.0),
                    gpui_kit::gpui::transparent_black(),
                    gpui_kit::gpui::BorderStyle::Solid,
                ));
            }
        },
    )
    .w(px(width_px))
    .h(px(height_px))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_1106_pixels_and_21_sparkle_pixels() {
        let pixels = logo_pixels();
        assert_eq!(pixels.len(), 1106);
        let sparkles = pixels.iter().filter(|p| p.is_sparkle).count();
        assert_eq!(sparkles, 21);
        for p in pixels {
            assert!((0.0..=1.0).contains(&p.cx));
            assert!((0.0..=1.0).contains(&p.cy));
            assert!(p.w > 0.0 && p.h > 0.0);
        }
    }
}
