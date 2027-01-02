use super::canvas::render_page_surface;
use crate::shell::FolioShell;
use crate::shell::render::home::motion;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    canvas, div, px, rgb, uniform_list,
};
use gpui_kit::prelude::FluentBuilder as _;

impl FolioShell {
    pub(super) fn render_doc_viewer_rail(
        &self,
        total_pages: usize,
        cols: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let pages_lbl = self.t(&LocalizedMessage::new(keys::IDE_VIEWER_TAB_PAGES));
        let outline_lbl = self.t(&LocalizedMessage::new(keys::IDE_VIEWER_TAB_OUTLINE));

        let rail_tabs = div().w_full().px_2().pb_2().child(
            TabBar::new("doc-viewer-rail-tabs")
                .pill()
                .xsmall()
                .selected_index(usize::from(self.doc_viewer.rail_outline))
                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                    this.doc_viewer.rail_outline = *idx == 1;
                    cx.notify();
                }))
                .child(Tab::new().label(pages_lbl))
                .child(Tab::new().label(outline_lbl)),
        );

        let rail_body = if self.doc_viewer.rail_outline {
            motion::section_fade_in(
                "doc-rail-outline",
                self.render_doc_viewer_outline_list(cols, cx),
            )
        } else {
            motion::section_fade_in(
                "doc-rail-thumbs",
                self.render_doc_viewer_thumbs_list(total_pages, cols, cx),
            )
        };

        let rail_width_cell = std::rc::Rc::clone(&self.doc_viewer.rail_width);
        div()
            .relative()
            .size_full()
            .bg(cx.theme().sidebar)
            .pt_2()
            .v_flex()
            .child(
                canvas(
                    move |bounds, _, _| {
                        let w = f32::from(bounds.size.width);
                        if w > 40.0 {
                            rail_width_cell.set(w);
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(rail_tabs)
            .child(div().flex_1().min_h_0().w_full().child(rail_body))
    }

    fn render_doc_viewer_thumbs_list(
        &self,
        total_pages: usize,
        cols: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if total_pages == 0 {
            let rail_w = self.doc_viewer.rail_width.get().max(120.0);
            let skel_w = (rail_w * 0.56).clamp(64.0, 120.0);
            let skel_h = (skel_w * self.page_aspect_ratio()).round();
            let mut skel = div().w_full().py_2().v_flex().items_center().gap_3();
            for _ in 0..4 {
                skel = skel.child(
                    Skeleton::new()
                        .secondary()
                        .w(px(skel_w))
                        .h(px(skel_h))
                        .rounded(px(3.0)),
                );
            }
            return skel.into_any_element();
        }

        let rail_w = self.doc_viewer.rail_width.get().max(120.0);
        let thumb_w = (rail_w - 36.0).clamp(64.0, 260.0);
        let thumb_h = (thumb_w * self.page_aspect_ratio()).round();
        let cols_safe = cols.max(1);

        uniform_list(
            "doc-viewer-thumb-rail",
            total_pages,
            cx.processor(move |this, range: std::ops::Range<usize>, _win, cx| {
                let active = this.doc_viewer.active_page;
                if range
                    .clone()
                    .any(|idx| !this.pdf_studio.thumb_cache.contains_key(&idx))
                {
                    this.request_pdf_thumbs(range.clone(), cx);
                }
                let mut out = Vec::with_capacity(range.len());
                for idx in range {
                    let is_active = idx == active;
                    let cached = this.pdf_studio.thumb_cache.get(&idx).cloned();
                    let has_img = cached.is_some();
                    let thumb_body = render_page_surface(idx, cached, true, cx);
                    out.push(
                        div()
                            .id(ElementId::Name(format!("doc-thumb-{idx}").into()))
                            .w_full()
                            .py_1p5()
                            .rounded(cx.theme().radius)
                            .hover(|s| s.bg(cx.theme().secondary.opacity(0.45)))
                            .v_flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.doc_viewer.active_page = idx;
                                this.doc_viewer.scroll
                                    .scroll_to_item(idx / cols_safe, ScrollStrategy::Top);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(thumb_w))
                                    .h(px(thumb_h))
                                    .rounded(px(2.0))
                                    .bg(if has_img {
                                        rgb(0x00FF_FFFF).into()
                                    } else {
                                        cx.theme().popover
                                    })
                                    .when(is_active, |el| {
                                        el.border_2().border_color(cx.theme().primary)
                                    })
                                    .when(!is_active, |el| {
                                        el.border_1().border_color(cx.theme().border)
                                    })
                                    .shadow_xs()
                                    .overflow_hidden()
                                    .child(thumb_body),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .when(is_active, |el| el.font_weight(FontWeight::SEMIBOLD))
                                    .text_color(if is_active {
                                        cx.theme().foreground
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(SharedString::from(format!("{}", idx + 1))),
                            ),
                    );
                }
                out
            }),
        )
        .size_full()
        .into_any_element()
    }

    fn collect_effective_outline_items(
        &self,
    ) -> Vec<folio_authoring::typst::PdfOutlineItem> {
        if !self.pdf_studio.outline_items.is_empty() {
            return self.pdf_studio.outline_items.clone();
        }
        let Some(ws) = self.workspace.as_ref() else {
            return Vec::new();
        };
        let total_pages = self.pdf_studio.page_count.max(1);
        let included: Vec<_> = self
            .pdf_studio
            .entries
            .iter()
            .filter(|e| e.included && !e.is_toc)
            .collect();
        if included.is_empty() {
            return Vec::new();
        }

        let mut raw_headings: Vec<(u8, String)> = Vec::new();
        for entry in &included {
            let id = folio_kernel::DocumentId::from_path(&entry.relative_path);
            let text = ws
                .buffer(&id)
                .map(folio_authoring::workspace::DocumentBuffer::text)
                .or_else(|| {
                    folio_authoring::workspace::read_workspace_doc_text(
                        ws.root(),
                        &entry.relative_path,
                    )
                });
            let Some(text) = text else {
                continue;
            };
            extract_headings_from_source(&text, entry.is_markdown, &mut raw_headings);
        }

        let total_headings = raw_headings.len().max(1);
        raw_headings
            .into_iter()
            .enumerate()
            .map(|(ix, (level, title))| {
                let page_1 = ((ix * total_pages) / total_headings) + 1;
                folio_authoring::typst::PdfOutlineItem {
                    level: usize::from(level),
                    title,
                    page_1: page_1.min(total_pages),
                }
            })
            .collect()
    }

    fn render_doc_viewer_outline_list(
        &self,
        cols: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items = self.collect_effective_outline_items();
        if items.is_empty() {
            if self.pdf_studio.compiling {
                let mut list = div().w_full().p_2().v_flex().gap_2();
                for w in [120.0, 96.0, 108.0, 88.0, 114.0] {
                    list = list.child(
                        Skeleton::new()
                            .secondary()
                            .w(px(w))
                            .h(px(12.0))
                            .rounded(cx.theme().radius),
                    );
                }
                return list.into_any_element();
            }
            return div()
                .w_full()
                .p_3()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::IDE_VIEWER_OUTLINE_EMPTY)))
                .into_any_element();
        }

        let cols_safe = cols.max(1);
        let active_page_1 = self.doc_viewer.active_page.saturating_add(1);
        let active_idx = items.iter().rposition(|item| item.page_1 <= active_page_1);

        let mut list = div()
            .id("doc-viewer-outline-scroll")
            .size_full()
            .overflow_y_scrollbar()
            .p_1p5()
            .v_flex()
            .gap_0p5();

        for (ix, item) in items.iter().enumerate() {
            let is_active = active_idx == Some(ix);
            let indent = px(
                f32::from(u8::try_from(item.level.saturating_sub(1).min(3)).unwrap_or(0)) * 10.0,
            );
            let target_page_0 = item.page_1.saturating_sub(1);
            list = list.child(
                ListItem::new(("doc-outline-item", ix))
                    .rounded(cx.theme().radius)
                    .px_1p5()
                    .py_1()
                    .selected(is_active)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.doc_viewer.active_page = target_page_0;
                        this.doc_viewer.scroll
                            .scroll_to_item(target_page_0 / cols_safe, ScrollStrategy::Top);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w_full()
                            .pl(indent)
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .when(is_active, |el| el.font_weight(FontWeight::SEMIBOLD))
                                    .text_color(if is_active {
                                        cx.theme().foreground
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .truncate()
                                    .child(SharedString::from(item.title.clone())),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(SharedString::from(item.page_1.to_string())),
                            ),
                    ),
            );
        }

        list.into_any_element()
    }
}

fn extract_headings_from_source(
    text: &str,
    is_markdown: bool,
    out: &mut Vec<(u8, String)>,
) {
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.is_empty() {
            continue;
        }
        let marker = if is_markdown { '#' } else { '=' };
        let count = trimmed.bytes().take_while(|&b| b == marker as u8).count();
        if (1..=3).contains(&count) && trimmed.as_bytes().get(count) == Some(&b' ') {
            let title = trimmed[count + 1..].trim();
            if !title.is_empty() {
                let level = u8::try_from(count).unwrap_or(1);
                out.push((level, title.to_owned()));
            }
        }
    }
}
