use crate::shell::FolioShell;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, Image, ImageSource, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, div, img, px, relative, rgb, uniform_list,
};
use std::sync::Arc;

impl FolioShell {
    pub(super) fn render_doc_viewer_compiling_skeleton(
        &self,
        rail_w: f32,
        cols: usize,
        sheet_w: f32,
        sheet_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut row = div()
            .w_full()
            .px_6()
            .py_6()
            .h_flex()
            .items_start()
            .justify_center()
            .gap_6();
        for idx in 0..cols.min(3) {
            row = row.child(
                div()
                    .id(ElementId::Name(format!("doc-skel-sheet-{idx}").into()))
                    .w(px(sheet_w))
                    .h(px(sheet_h))
                    .flex_shrink_0()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .shadow_lg()
                    .overflow_hidden()
                    .child(render_sheet_skeleton(cx)),
            );
        }

        div()
            .size_full()
            .h_flex()
            .overflow_hidden()
            .children(self.doc_viewer.rail_open.then(|| {
                div()
                    .w(px(rail_w))
                    .h_full()
                    .flex_shrink_0()
                    .border_r_1()
                    .border_color(cx.theme().border)
                    .overflow_hidden()
                    .child(self.render_doc_viewer_rail(0, cols, cx))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(cx.theme().muted)
                    .overflow_hidden()
                    .child(row),
            )
            .into_any_element()
    }

    pub(super) fn render_doc_viewer_spread_canvas(
        &self,
        total_pages: usize,
        cols: usize,
        sheet_w: f32,
        sheet_h: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let cols_safe = cols.max(1);
        let row_count = total_pages.div_ceil(cols_safe);
        let zoom_pct = self.doc_viewer.zoom_pct.clamp(40, 200);

        div()
            .flex_1()
            .h_full()
            .bg(cx.theme().muted)
            .child(
                uniform_list(
                    "doc-viewer-spread-list",
                    row_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _win, cx| {
                        if let (Some(first_row), Some(last_row)) =
                            (range.clone().next(), range.clone().last())
                        {
                            let p_start = (first_row * cols_safe).min(total_pages);
                            let p_end = ((last_row + 1) * cols_safe).min(total_pages);
                            if p_start < p_end {
                                this.request_pdf_pages_at_zoom(p_start..p_end, zoom_pct, cx);
                            }
                        }
                        let mut out = Vec::with_capacity(range.len());
                        for row_idx in range {
                            let start_idx = row_idx * cols_safe;
                            let end_idx = (start_idx + cols_safe).min(total_pages);
                            let mut row = div()
                                .id(ElementId::Name(format!("doc-spread-row-{row_idx}").into()))
                                .w_full()
                                .px_6()
                                .py_3()
                                .h_flex()
                                .items_start()
                                .justify_center()
                                .gap_6();
                            for page_idx in start_idx..end_idx {
                                let cached = this
                                    .pdf_studio
                                    .page_cache
                                    .get(&(page_idx, zoom_pct))
                                    .cloned()
                                    .or_else(|| {
                                        this.pdf_studio
                                            .page_cache
                                            .iter()
                                            .find(|((p, _), _)| *p == page_idx)
                                            .map(|(_, img)| Arc::clone(img))
                                    })
                                    .or_else(|| this.pdf_studio.thumb_cache.get(&page_idx).cloned());
                                row = row.child(render_spread_sheet(
                                    cached,
                                    page_idx,
                                    sheet_w,
                                    sheet_h,
                                    cx,
                                ));
                            }
                            out.push(row);
                        }
                        out
                    }),
                )
                .track_scroll(&self.doc_viewer.scroll)
                .size_full(),
            )
    }
}

fn render_spread_sheet(
    cached: Option<Arc<Image>>,
    page_idx: usize,
    sheet_w: f32,
    sheet_h: f32,
    cx: &gpui_kit::App,
) -> impl IntoElement + use<> {
    let has_img = cached.is_some();
    let body = render_page_surface(page_idx, cached, false, cx);
    div()
        .id(ElementId::Name(format!("doc-spread-sheet-{page_idx}").into()))
        .w(px(sheet_w))
        .h(px(sheet_h))
        .flex_shrink_0()
        .rounded(px(2.0))
        .border_1()
        .border_color(cx.theme().border)
        .bg(if has_img {
            rgb(0x00FF_FFFF).into()
        } else {
            cx.theme().popover
        })
        .shadow_md()
        .overflow_hidden()
        .child(body)
}

pub(super) fn render_page_surface(
    _page_idx: usize,
    cached: Option<Arc<Image>>,
    is_thumb: bool,
    cx: &gpui_kit::App,
) -> AnyElement {
    if let Some(image) = cached {
        img(ImageSource::Image(image)).size_full().into_any_element()
    } else if is_thumb {
        render_thumb_skeleton(cx)
    } else {
        render_sheet_skeleton(cx)
    }
}

fn render_thumb_skeleton(cx: &gpui_kit::App) -> AnyElement {
    div()
        .size_full()
        .p_2()
        .v_flex()
        .gap_1p5()
        .child(
            Skeleton::new()
                .w(relative(0.58))
                .h(px(4.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w_full()
                .h(px(3.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.86))
                .h(px(3.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.68))
                .h(px(3.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.92))
                .h(px(3.0))
                .rounded(cx.theme().radius),
        )
        .into_any_element()
}

fn render_sheet_skeleton(cx: &gpui_kit::App) -> AnyElement {
    div()
        .size_full()
        .p_8()
        .v_flex()
        .gap_3()
        .child(
            Skeleton::new()
                .w(relative(0.46))
                .h(px(14.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w_full()
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.94))
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.78))
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w_full()
                .h(px(96.0))
                .my_2()
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w_full()
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.84))
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .child(
            Skeleton::new()
                .secondary()
                .w(relative(0.62))
                .h(px(8.0))
                .rounded(cx.theme().radius),
        )
        .into_any_element()
}
