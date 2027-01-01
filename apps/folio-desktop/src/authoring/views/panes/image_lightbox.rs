//! Isolated, 120fps-friendly image lightbox view with dynamic viewport sizing,
//! retained GPU image caching, proportional zoom, and backdrop-captured panning.

use std::path::PathBuf;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::gpui::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _, Point, Render,
    RetainAllImageCache, ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, img, px,
};

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;

/// Self-contained lightbox entity so pan/zoom `cx.notify()` only re-renders the
/// modal overlay instead of rebuilding the entire `FolioShell`.
pub(crate) struct ImageLightboxView {
    path: PathBuf,
    display_name: SharedString,
    natural_size: Option<(f32, f32)>,
    image_cache: Entity<RetainAllImageCache>,
    zoom: f32,
    pan: Point<gpui_kit::Pixels>,
    dragging: bool,
    drag_start: Point<gpui_kit::Pixels>,
    on_close: Box<dyn Fn(&mut Window, &mut gpui_kit::App) + 'static>,
}

impl ImageLightboxView {
    pub(crate) fn new(
        path: PathBuf,
        image_cache: Entity<RetainAllImageCache>,
        on_close: impl Fn(&mut Window, &mut gpui_kit::App) + 'static,
    ) -> Self {
        let display_name = path
            .file_name()
            .map_or_else(
                || path.to_string_lossy().into_owned(),
                |n| n.to_string_lossy().into_owned(),
            )
            .into();
        #[expect(clippy::cast_precision_loss)]
        let natural_size = imagesize::size(&path)
            .ok()
            .filter(|dim| dim.width > 0 && dim.height > 0)
            .map(|dim| (dim.width as f32, dim.height as f32));

        Self {
            path,
            display_name,
            natural_size,
            image_cache,
            zoom: 1.0,
            pan: Point::default(),
            dragging: false,
            drag_start: Point::default(),
            on_close: Box::new(on_close),
        }
    }

    pub(crate) fn path(&self) -> &PathBuf {
        &self.path
    }

    fn fit_size(&self, avail_w: f32, avail_h: f32) -> (f32, f32) {
        let Some((nat_w, nat_h)) = self.natural_size else {
            return (avail_w, avail_h);
        };
        let scale = (avail_w / nat_w).min(avail_h / nat_h).max(0.01);
        (nat_w * scale, nat_h * scale)
    }

    fn set_zoom(&mut self, next_zoom: f32, cx: &mut Context<Self>) {
        let prev = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let next = next_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if (next - prev).abs() < f32::EPSILON {
            return;
        }
        let ratio = next / prev;
        self.pan = Point::new(self.pan.x * ratio, self.pan.y * ratio);
        self.zoom = next;
        cx.notify();
    }

    fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.zoom = 1.0;
        self.pan = Point::default();
        cx.notify();
    }
}

impl Render for ImageLightboxView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let vp_w = f32::from(viewport.width).max(320.0);
        let vp_h = f32::from(viewport.height).max(240.0);

        // Leave responsive breathing room around the modal on any screen size.
        let pad_x = (vp_w * 0.04).clamp(16.0, 48.0);
        let pad_y = (vp_h * 0.04).clamp(16.0, 48.0);
        let card_w = (vp_w - pad_x * 2.0).max(280.0);
        let card_h = (vp_h - pad_y * 2.0).max(200.0);
        // Header (~40px) + padding (~24px).
        let canvas_w = (card_w - 24.0).max(160.0);
        let canvas_h = (card_h - 68.0).max(120.0);

        let (fit_w, fit_h) = self.fit_size(canvas_w, canvas_h);
        let zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let img_w = fit_w * zoom;
        let img_h = fit_h * zoom;
        #[expect(clippy::cast_possible_truncation)]
        let zoom_pct = (zoom * 100.0).round() as i32;
        let pan = self.pan;
        let is_dragging = self.dragging;

        let dims_label: Option<SharedString> = self.natural_size.map(|(w, h)| {
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            format!("{} × {}", w as u32, h as u32).into()
        });

        div()
            .image_cache(self.image_cache.clone())
            .id("agent-image-lightbox-backdrop")
            .absolute()
            .inset_0()
            .bg(cx.theme().background)
            .flex()
            .items_center()
            .justify_center()
            .px(px(pad_x))
            .py(px(pad_y))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.dragging {
                    let next_pan = Point::new(
                        ev.position.x - this.drag_start.x,
                        ev.position.y - this.drag_start.y,
                    );
                    if next_pan != this.pan {
                        this.pan = next_pan;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.dragging {
                        this.dragging = false;
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                (this.on_close)(window, cx);
            }))
            .child(
                div()
                    .id("agent-image-lightbox-card")
                    .w(px(card_w))
                    .h(px(card_h))
                    .v_flex()
                    .gap_2()
                    .p_3()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(self.display_name.clone()),
                                    )
                                    .children(dims_label.map(|lbl| {
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lbl)
                                    })),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        Button::new("lightbox-zoom-out")
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::ZoomOut)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_zoom(this.zoom / 1.25, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("lightbox-zoom-reset")
                                            .ghost()
                                            .xsmall()
                                            .label(format!("{zoom_pct}%"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.reset_view(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("lightbox-zoom-in")
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::ZoomIn)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_zoom(this.zoom * 1.25, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("agent-image-lightbox-close")
                                            .ghost()
                                            .xsmall()
                                            .icon(IconName::Close)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                (this.on_close)(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("lightbox-zoom-viewport")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().muted.opacity(0.25))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(if is_dragging {
                                gpui_kit::CursorStyle::ClosedHand
                            } else {
                                gpui_kit::CursorStyle::OpenHand
                            })
                            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                                let dy = match ev.delta {
                                    ScrollDelta::Pixels(p) => f32::from(p.y),
                                    ScrollDelta::Lines(l) => l.y * 24.0,
                                };
                                if dy.abs() > 0.01 {
                                    let factor = (1.0 + dy * 0.0025).clamp(0.75, 1.35);
                                    this.set_zoom(this.zoom * factor, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                    this.dragging = true;
                                    this.drag_start = Point::new(
                                        ev.position.x - this.pan.x,
                                        ev.position.y - this.pan.y,
                                    );
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .relative()
                                    .left(pan.x)
                                    .top(pan.y)
                                    .flex_none()
                                    .child(
                                        img(self.path.clone())
                                            .w(px(img_w))
                                            .h(px(img_h))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            ),
                    ),
            )
    }
}
