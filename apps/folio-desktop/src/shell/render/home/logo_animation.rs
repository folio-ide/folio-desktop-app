//! GPU-native pixel-wave animation renderer for the Folio wordmark in Home.
//!
//! Uses geometry parsed by [`super::logo_pixels`] during `0.0 → 1.0 s`, then swaps
//! to the exact cached `folio-wordmark.svg` vector once settled (0% idle CPU).

use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::base::motion::{Easing, Presence, Transition};
use gpui_kit::gpui::{
    AnyElement, App, Bounds, ElementId, Hsla, IntoElement as _, Pixels, Styled as _, Window,
    canvas, point, px, quad, size,
};

pub(crate) use super::logo_pixels::LOGO_ASPECT_RATIO;
use super::logo_pixels::logo_pixels;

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
                    Bounds::new(
                        point(px(ox + px_x - w * 0.5), px(oy + px_y - h * 0.5)),
                        size(px(w), px(h)),
                    ),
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
