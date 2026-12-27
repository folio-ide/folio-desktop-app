use super::PreviewImageContext;
use folio_kernel::DocumentId;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::gpui::uniform_list;
use gpui_kit::{App, ImageSource, IntoElement, ParentElement as _, SharedString, Styled as _, div, img, px};
use std::sync::Arc;

pub(super) fn render_lazy_pdf_preview(
    doc_id: &DocumentId,
    page_count: usize,
    width_pt: f32,
    height_pt: f32,
    image_ctx: &PreviewImageContext,
    empty_label: SharedString,
    cx: &App,
) -> impl IntoElement {
    if page_count == 0 {
        return centered_message(empty_label, cx).into_any_element();
    }
    let zoom_pct = if image_ctx.zoom_pct == 0 {
        100
    } else {
        image_ctx.zoom_pct.clamp(25, 250)
    };
    let zoom_factor = f32::from(zoom_pct) / 100.0;
    let scale = (640.0_f32 / width_pt.max(1.0)) * zoom_factor;
    let card_w = width_pt * scale;
    let card_h = height_pt * scale;

    let doc_id = doc_id.clone();
    let pages_cache = Arc::clone(&image_ctx.lazy_pdf_pages);
    let request_cb = image_ctx.on_request_pdf_pages.clone();

    div()
        .size_full()
        .bg(cx.theme().muted)
        .child(
            uniform_list(
                "preview-lazy-pdf-list",
                page_count,
                move |range, _window, cx| {
                    if let Some(ref cb) = request_cb {
                        cb(doc_id.clone(), range.clone(), cx);
                    }
                    range
                        .map(|idx| {
                            let page_num = idx + 1;
                            let cached_img = pages_cache.get(&(doc_id.clone(), idx));
                            let inner = if let Some(image) = cached_img {
                                img(ImageSource::Image(Arc::clone(image)))
                                    .size_full()
                                    .into_any_element()
                            } else {
                                div()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(Spinner::new().small().color(cx.theme().primary))
                                    .into_any_element()
                            };

                            div()
                                .w_full()
                                .pb_4()
                                .pt_3()
                                .v_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(card_w))
                                        .h(px(card_h))
                                        .bg(gpui_kit::rgb(0x00FF_FFFF))
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .rounded(cx.theme().radius)
                                        .shadow_sm()
                                        .overflow_hidden()
                                        .child(inner),
                                )
                                .children((page_count > 1).then(|| {
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(cx.theme().radius)
                                        .bg(cx.theme().secondary)
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{page_num} / {page_count}"))
                                }))
                        })
                        .collect()
                },
            )
            .size_full()
            .track_scroll(&image_ctx.pdf_scroll_handle),
        )
        .into_any_element()
}

pub(super) fn centered_message(text: SharedString, cx: &App) -> impl IntoElement {
    div()
        .size_full()
        .v_flex()
        .items_center()
        .justify_center()
        .px_6()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}
