//! Advanced full-project Document Viewer (responsive multi-column pages + Páginas/Índice rail).

mod canvas;
mod rail;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    Window, div, px,
};

use crate::shell::FolioShell;

pub(super) const RAIL_WIDTH: f32 = 164.0;
const BASE_SHEET_WIDTH: f32 = 560.0;
const SHEET_GAP: f32 = 24.0;

/// State for the full-project Document Viewer.
pub(crate) struct DocViewerState {
    pub(crate) open: bool,
    pub(crate) rail_outline: bool,
    pub(crate) rail_width: std::rc::Rc<std::cell::Cell<f32>>,
    pub(crate) active_page: usize,
    pub(crate) zoom_pct: u16,
    pub(crate) scroll: gpui_kit::gpui::UniformListScrollHandle,
}

impl Default for DocViewerState {
    fn default() -> Self {
        Self {
            open: false,
            rail_outline: false,
            rail_width: std::rc::Rc::new(std::cell::Cell::new(RAIL_WIDTH)),
            active_page: 0,
            zoom_pct: 72,
            scroll: gpui_kit::gpui::UniformListScrollHandle::new(),
        }
    }
}

impl FolioShell {
    /// Opens the full-project Document Viewer and compiles the project bundle.
    pub(crate) fn open_document_viewer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.prepare_pdf_bundle_state() {
            return;
        }
        self.doc_viewer.open = true;
        self.project_settings_open = false;
        self.assets_catalog.open = false;
        self.bibliography.open = false;
        self.diagrams.open = false;
        self.charts.open = false;
        self.doc_viewer.active_page = 0;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        self.notify_duplicate_numbered_files(window, cx);
        self.recompile_pdf_studio(cx);
        cx.notify();
    }

    pub(in crate::authoring::views) fn render_document_viewer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let total_pages = self.pdf_studio.page_count;
        let current_page = if total_pages == 0 {
            0
        } else {
            self.doc_viewer.active_page.min(total_pages - 1) + 1
        };
        let (cols, sheet_w, sheet_h) = self.compute_doc_viewer_grid(window);

        let subbar = self.render_doc_viewer_subbar(current_page, total_pages, cx);
        let body = if let Some(err) = self.pdf_studio.error.clone() {
            let err_title = self.t(&LocalizedMessage::new(keys::IDE_COMPILATION_ERROR));
            render_doc_viewer_error(err_title, err, cx)
        } else if self.pdf_studio.compiling && total_pages == 0 {
            self.render_doc_viewer_compiling_skeleton(cols, sheet_w, sheet_h, cx)
        } else if total_pages == 0 {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::PREVIEW_EMPTY)))
                .into_any_element()
        } else {
            h_resizable("doc-viewer-split")
                .child(
                    resizable_panel()
                        .size(px(RAIL_WIDTH))
                        .size_range(px(120.0)..px(360.0))
                        .child(self.render_doc_viewer_rail(total_pages, cols, cx)),
                )
                .child(resizable_panel().child(self.render_doc_viewer_spread_canvas(
                    total_pages,
                    cols,
                    sheet_w,
                    sheet_h,
                    cx,
                )))
                .into_any_element()
        };

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(subbar)
            .child(div().flex_1().min_h_0().w_full().child(body))
            .into_any_element()
    }

    fn compute_doc_viewer_grid(&self, window: &Window) -> (usize, f32, f32) {
        let zoom_factor = f32::from(self.doc_viewer.zoom_pct.clamp(40, 200)) / 100.0;
        let sheet_w = (BASE_SHEET_WIDTH * zoom_factor).round();
        let sheet_h = (sheet_w * self.page_aspect_ratio()).round();

        let viewport_w = f32::from(window.viewport_size().width);
        let sidebar_w = if self.sidebar_open { 236.0 } else { 0.0 };
        let agent_w = if self.agent_panel.open { 360.0 } else { 0.0 };
        let rail_w = self.doc_viewer.rail_width.get().max(120.0);
        let avail_w = (viewport_w - sidebar_w - agent_w - rail_w - 48.0).max(sheet_w);

        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cols = ((avail_w + SHEET_GAP) / (sheet_w + SHEET_GAP))
            .floor()
            .max(1.0) as usize;
        (cols, sheet_w, sheet_h)
    }

    pub(super) fn page_aspect_ratio(&self) -> f32 {
        let base = 842.0_f32 / 595.0_f32;
        if matches!(
            self.pdf_studio.config.orientation,
            folio_authoring::typst::PageOrientation::Landscape
        ) {
            1.0 / base
        } else {
            base
        }
    }

    fn render_doc_viewer_subbar(
        &self,
        current_page: usize,
        total_pages: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chapter_lbl = self.t(&LocalizedMessage::new(keys::IDE_PREVIEW_SCOPE_CHAPTER));
        let doc_lbl = self.t(&LocalizedMessage::new(keys::IDE_PREVIEW_SCOPE_DOCUMENT));
        let page_lbl = (total_pages > 0).then(|| {
            self.t(
                &LocalizedMessage::new(keys::IDE_PREVIEW_PAGE_OF)
                    .with_arg("current", current_page.to_string())
                    .with_arg("total", total_pages.to_string()),
            )
        });
        let zoom_pct = self.doc_viewer.zoom_pct.clamp(40, 200);

        let scope_toggle = TabBar::new("doc-viewer-scope-tabs")
            .pill()
            .xsmall()
            .selected_index(1)
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                if *idx == 0 {
                    this.doc_viewer.open = false;
                    cx.notify();
                }
            }))
            .child(Tab::new().label(chapter_lbl))
            .child(Tab::new().label(doc_lbl));

        let right_controls = div()
            .h_flex()
            .items_center()
            .gap_2()
            .children(page_lbl.map(|lbl| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(lbl)
            }))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("doc-viewer-zoom-out")
                            .ghost()
                            .xsmall()
                            .disabled(zoom_pct <= 40)
                            .icon(LucideIcon::Minus)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.doc_viewer.zoom_pct =
                                    this.doc_viewer.zoom_pct.saturating_sub(12).max(40);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(40.0))
                            .text_center()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(format!("{zoom_pct} %")),
                    )
                    .child(
                        Button::new("doc-viewer-zoom-in")
                            .ghost()
                            .xsmall()
                            .disabled(zoom_pct >= 200)
                            .icon(LucideIcon::Plus)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.doc_viewer.zoom_pct =
                                    (this.doc_viewer.zoom_pct + 12).min(200);
                                cx.notify();
                            })),
                    ),
            );

        div()
            .w_full()
            .h(px(36.0))
            .px_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .h_flex()
            .items_center()
            .justify_between()
            .child(scope_toggle)
            .child(right_controls)
    }
}

fn render_doc_viewer_error(title: SharedString, err: String, cx: &gpui_kit::App) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            div()
                .w_full()
                .max_w(px(540.0))
                .p_4()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().danger.opacity(0.45))
                .bg(cx.theme().danger.opacity(0.08))
                .v_flex()
                .gap_2()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().danger)
                        .child(
                            Icon::new(LucideIcon::TriangleAlert)
                                .xsmall()
                                .text_color(cx.theme().danger),
                        )
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(err),
                ),
        )
        .into_any_element()
}
