use crate::shell::FolioShell;
use folio_kernel::DocumentId;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::gpui::{
    Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, ParentElement as _, Point, ScrollDelta, ScrollEvent, SharedString,
    Styled as _, StyledImage as _, div, img, px,
};

impl FolioShell {
    pub(crate) fn render_image_viewer_pane(
        &self,
        doc_id: &DocumentId,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let rel_path = doc_id.as_str().to_owned();
        let full_path = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().join(doc_id.as_str()));

        let size_label = full_path
            .as_ref()
            .and_then(|path| folio_authoring::workspace::file_size_bytes(path))
            .map(|bytes| {
                if bytes >= 1024 * 1024 {
                    #[expect(clippy::cast_precision_loss)]
                    let mb = bytes as f64 / (1024.0 * 1024.0);
                    format!("{mb:.1} MB")
                } else if bytes >= 1024 {
                    format!("{} KB", bytes / 1024)
                } else {
                    format!("{bytes} B")
                }
            });

        let meta_text: SharedString = match size_label {
            Some(sz) => format!("{rel_path}  ·  {sz}").into(),
            None => rel_path.into(),
        };

        let zoom = self.image_viewer_zoom.clamp(0.2, 6.0);
        let pan = self.image_viewer_pan;
        let zoom_pct = (zoom * 100.0).round() as i32;
        let base_w = 720.0 * zoom;
        let base_h = 520.0 * zoom;

        div()
            .id("image-viewer-pane")
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(meta_text),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("img-pane-zoom-out")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomOut)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom =
                                            (this.image_viewer_zoom / 1.25).clamp(0.2, 6.0);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("img-pane-zoom-reset")
                                    .ghost()
                                    .xsmall()
                                    .label(format!("{zoom_pct}%"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom = 1.0;
                                        this.image_viewer_pan = Point::default();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("img-pane-zoom-in")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomIn)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom =
                                            (this.image_viewer_zoom * 1.25).clamp(0.2, 6.0);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .image_cache(self.assets_catalog.image_cache.clone())
                    .id("image-viewer-canvas")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_grab()
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                        if ev.modifiers.control {
                            let dy = match ev.delta {
                                ScrollDelta::Pixels(p) => f32::from(p.y),
                                ScrollDelta::Lines(l) => l.y * 24.0,
                            };
                            let factor = (1.0 + dy * 0.0025).clamp(0.75, 1.35);
                            this.image_viewer_zoom =
                                (this.image_viewer_zoom * factor).clamp(0.2, 6.0);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.image_viewer_dragging = true;
                            this.image_viewer_drag_start = Point::new(
                                ev.position.x - this.image_viewer_pan.x,
                                ev.position.y - this.image_viewer_pan.y,
                            );
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        if this.image_viewer_dragging {
                            this.image_viewer_pan = Point::new(
                                ev.position.x - this.image_viewer_drag_start.x,
                                ev.position.y - this.image_viewer_drag_start.y,
                            );
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| {
                            this.image_viewer_dragging = false;
                            cx.notify();
                        }),
                    )
                    .children(full_path.map(|path| {
                        div()
                            .relative()
                            .left(pan.x)
                            .top(pan.y)
                            .flex_none()
                            .child(
                                img(path)
                                    .w(px(base_w))
                                    .h(px(base_h))
                                    .object_fit(ObjectFit::Contain)
                                    .rounded(cx.theme().radius),
                            )
                    })),
            )
    }
}
