//! Style Studio view with full-width underline tabs (`Page Layout` | `Design & Blocks`),
//! spacious responsive design workspace, and minimal live PDF preview.

mod ast_rules;
mod files_tab;
mod layout_tab;

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};

use super::design_tab::{render_design_hover_popover, render_design_tab};
use super::layout_section::render_color_popover;
use super::model::{
    PdfColorTarget, PdfLayoutCallbacks, PdfStudioDrop, PdfStudioLabels, PdfStudioState,
    PdfStudioTab,
};

/// Renders the full-width responsive Style Studio with `Page Layout` and `Design & Blocks`.
#[expect(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn render_pdf_studio<V: 'static>(
    state: &PdfStudioState,
    labels: &PdfStudioLabels,
    avail_w: f32,
    viewport_h: f32,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_apply_changes: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_discard_changes: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_ast_override: ast_rules::AstOverrideCb,
    on_export: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_select_tab: impl Fn(PdfStudioTab, &mut Window, &mut App) + 'static,
    on_cycle_paper: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_orientation: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_margin: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_font_picker: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_font_size: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_zoom_out: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_zoom_reset: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_zoom_in: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_edit_source: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_toggle_page_break: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_toggle_page_numbers: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_toggle_toc: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_request_visible_pages: impl Fn(std::ops::Range<usize>, &mut App) + 'static,
    on_create_main_typ: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    color_hex_input: &Entity<InputState>,
    design_filter_input: &Entity<InputState>,
    layout_callbacks: PdfLayoutCallbacks,
    cx: &mut Context<V>,
    _make_row_handlers: impl Fn(
        usize,
    ) -> (
        Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
        PdfStudioDrop,
    ),
) -> impl IntoElement {
    let has_typst_files = state.entries.iter().any(|e| !e.is_toc);
    let any_included = state.entries.iter().any(|e| !e.is_toc && e.included);
    let stack_vertical = avail_w < 920.0;

    let active_tab = match state.active_tab {
        PdfStudioTab::Design => PdfStudioTab::Design,
        PdfStudioTab::Files | PdfStudioTab::Layout => PdfStudioTab::Layout,
    };

    let controls_body = match active_tab {
        PdfStudioTab::Files | PdfStudioTab::Layout => layout_tab::render_pdf_layout_tab(
            state,
            labels,
            has_typst_files,
            on_cycle_paper,
            on_cycle_orientation,
            on_cycle_margin,
            on_open_font_picker,
            on_cycle_font_size,
            on_toggle_page_break,
            on_toggle_page_numbers,
            on_toggle_toc,
            layout_callbacks.toggle_section,
            layout_callbacks.open_color_picker,
            layout_callbacks.apply_preset,
            layout_callbacks.toggle_header,
            layout_callbacks.cycle_leading,
            layout_callbacks.toggle_justify,
            &on_ast_override,
            cx,
        ),
        PdfStudioTab::Design => {
            let on_heading = Rc::new(layout_callbacks.select_heading_style);
            let on_callout = Rc::new(layout_callbacks.select_callout_style);
            let on_toggle_design_lib = Rc::new(layout_callbacks.toggle_design_lib);
            let on_set_category = Rc::new(layout_callbacks.set_design_category);
            let on_ensure_preview = Rc::new(layout_callbacks.ensure_design_preview);
            let on_set_hovered = Rc::new(layout_callbacks.set_hovered_design);
            let on_insert_sample = Rc::new(layout_callbacks.insert_design_sample);
            render_design_tab(
                state,
                labels,
                design_filter_input,
                &on_heading,
                &on_callout,
                &on_toggle_design_lib,
                layout_callbacks.refresh_design_catalog,
                &on_set_category,
                layout_callbacks.toggle_design_only_active,
                &on_ensure_preview,
                &on_set_hovered,
                &on_insert_sample,
                cx,
            )
        }
    };

    let selected_idx = usize::from(active_tab == PdfStudioTab::Design);
    let on_select = Arc::new(on_select_tab);

    let header = div()
        .w_full()
        .px_4()
        .pt_3()
        .v_flex()
        .gap_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary.opacity(0.35))
        .child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::Palette)
                                .small()
                                .text_color(cx.theme().primary),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child("Style Studio"),
                        ),
                )
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            Button::new("pdf-studio-export")
                                .primary()
                                .xsmall()
                                .icon(LucideIcon::Download)
                                .loading(state.exporting)
                                .disabled(!any_included || state.compiling || state.exporting)
                                .label(if state.exporting {
                                    let pct = state.export_progress_pct.unwrap_or(0.0);
                                    SharedString::from(format!("Exporting {pct:.0}%…"))
                                } else {
                                    labels.export_label.clone()
                                })
                                .on_click(on_export),
                        )
                        .child(
                            Button::new("pdf-studio-export-word")
                                .outline()
                                .xsmall()
                                .icon(LucideIcon::FileText)
                                .disabled(!any_included || state.compiling || state.exporting)
                                .label(labels.export_word_label.clone())
                                .on_click(layout_callbacks.on_export_word),
                        )
                        .child(
                            Button::new("pdf-studio-close")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .on_click(on_close),
                        ),
                ),
        )
        .children(
            state
                .exporting
                .then_some(state.export_progress_pct)
                .flatten()
                .map(|pct| {
                    let export_phase = state
                        .export_stage
                        .as_deref()
                        .unwrap_or("Exporting PDF…");
                    div()
                        .w_full()
                        .v_flex()
                        .gap_1()
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(SharedString::from(export_phase.to_owned()))
                                .child(SharedString::from(format!("{pct:.0}%"))),
                        )
                        .child(
                            Progress::new("pdf-export-progress")
                                .xsmall()
                                .value(pct)
                                .color(cx.theme().primary),
                        )
                }),
        )
        .child(
            TabBar::new("style-studio-tabs")
                .underline()
                .selected_index(selected_idx)
                .on_click(move |idx: &usize, win, app| {
                    let tab = if *idx == 1 {
                        PdfStudioTab::Design
                    } else {
                        PdfStudioTab::Layout
                    };
                    on_select(tab, win, app);
                })
                .child(Tab::new().label(labels.layout_heading.clone()))
                .child(Tab::new().label(labels.section_design.clone())),
        );

    let draft_bar = state.has_unsaved_changes.then(|| {
        div()
            .w_full()
            .px_4()
            .py_2()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .border_b_1()
            .border_color(cx.theme().primary.opacity(0.35))
            .bg(cx.theme().primary.opacity(0.10))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(7.0))
                            .h(px(7.0))
                            .rounded_full()
                            .bg(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground)
                            .child("Unsaved style changes (preview only)"),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Button::new("style-studio-discard")
                            .outline()
                            .xsmall()
                            .label("Discard")
                            .on_click(on_discard_changes),
                    )
                    .child(
                        Button::new("style-studio-apply")
                            .primary()
                            .xsmall()
                            .label("Apply changes")
                            .on_click(on_apply_changes),
                    ),
            )
    });

    let design_workspace = div()
        .id("style-studio-workspace-scroll")
        .size_full()
        .min_w_0()
        .min_h_0()
        .overflow_y_scrollbar()
        .bg(cx.theme().background)
        .child(div().w_full().max_w_full().p_5().child(controls_body));

    let preview_avail_w = if stack_vertical {
        avail_w
    } else {
        (avail_w * 0.40).max(280.0)
    };
    let right_panel = super::sheets_panel::render_pdf_sheets_panel(
        state,
        labels,
        has_typst_files,
        preview_avail_w,
        on_zoom_out,
        on_zoom_reset,
        on_zoom_in,
        on_edit_source,
        on_request_visible_pages,
        on_create_main_typ,
        layout_callbacks.toggle_outline,
        layout_callbacks.jump_to_page,
        layout_callbacks.copy_selection,
        layout_callbacks.begin_selection,
        layout_callbacks.update_selection,
        layout_callbacks.end_selection,
        cx,
    );

    let controls_w = (avail_w * 0.60).clamp(360.0, 1400.0);
    let preview_w = (avail_w * 0.40).clamp(280.0, 960.0);
    let controls_h = (viewport_h * 0.48).clamp(240.0, 560.0);
    let preview_h = (viewport_h * 0.44).clamp(220.0, 560.0);

    let body = if stack_vertical {
        v_resizable("style-studio-split-v")
            .child(
                resizable_panel()
                    .size(px(controls_h))
                    .size_range(px(180.0)..px(viewport_h * 0.8))
                    .child(design_workspace),
            )
            .child(
                resizable_panel()
                    .size(px(preview_h))
                    .size_range(px(180.0)..px(viewport_h * 0.8))
                    .child(right_panel),
            )
            .into_any_element()
    } else {
        h_resizable("style-studio-split-h")
            .child(
                resizable_panel()
                    .size(px(controls_w))
                    .size_range(px(320.0)..px((avail_w * 0.8).max(360.0)))
                    .child(design_workspace),
            )
            .child(
                resizable_panel()
                    .size(px(preview_w))
                    .size_range(px(260.0)..px((avail_w * 0.65).max(300.0)))
                    .child(right_panel),
            )
            .into_any_element()
    };

    let color_popover = state.color_picker_target.map(|target| {
        let active_hex = match target {
            PdfColorTarget::Accent => state.config.accent_color.as_str(),
            PdfColorTarget::Text => state.config.text_color.as_str(),
        };
        let title = match target {
            PdfColorTarget::Accent => labels.accent_color_label.clone(),
            PdfColorTarget::Text => labels.text_color_label.clone(),
        };
        render_color_popover(
            title,
            active_hex,
            labels.swatches_label.clone(),
            color_hex_input,
            layout_callbacks.close_color_picker,
            layout_callbacks.select_hex_color,
            cx,
        )
        .into_any_element()
    });

    let design_hover_popover = (active_tab == PdfStudioTab::Design)
        .then(|| {
            let (pkg_id, cursor_pos) = state.hovered_design.as_ref()?;
            let pkg = state.design_catalog.iter().find(|p| p.id == *pkg_id)?;
            Some(render_design_hover_popover(state, pkg, *cursor_pos, cx))
        })
        .flatten();

    div()
        .relative()
        .size_full()
        .v_flex()
        .overflow_hidden()
        .bg(cx.theme().background)
        .child(header)
        .children(draft_bar)
        .child(div().flex_1().min_h_0().w_full().overflow_hidden().child(body))
        .children(color_popover)
        .children(design_hover_popover)
}
