use folio_kernel::{DiagnosticSource, Severity};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClipboardItem, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::{
    DiagnosticJumpCb, DiagnosticRow, DiagnosticSendCb, DiagnosticToggleFileCb,
    format_diagnostic_row,
};

/// Human-readable short label for a diagnostic source.
#[must_use]
pub(super) const fn source_badge_label(source: DiagnosticSource) -> &'static str {
    match source {
        DiagnosticSource::Engine => "Typst",
        DiagnosticSource::Analyzer => "Folio",
        DiagnosticSource::ExternalLsp => "LSP",
    }
}

pub(super) fn render_file_header(
    doc_id: SharedString,
    error_count: usize,
    warning_count: usize,
    collapsed: bool,
    on_toggle_file: DiagnosticToggleFileCb,
    cx: &App,
) -> impl IntoElement {
    let chevron = if collapsed {
        LucideIcon::ChevronRight
    } else {
        LucideIcon::ChevronDown
    };
    let toggle_doc = doc_id.clone();
    let total = error_count + warning_count;
    let count_color = if error_count > 0 {
        cx.theme().danger.opacity(0.85)
    } else if warning_count > 0 {
        cx.theme().warning.opacity(0.85)
    } else {
        cx.theme().muted_foreground
    };

    div()
        .id(ElementId::Name(format!("diag-file-{doc_id}").into()))
        .w_full()
        .h(px(26.0))
        .h_flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_3()
        .cursor_pointer()
        .hover(|style| style.bg(cx.theme().secondary.opacity(0.45)))
        .on_click(move |_, window, cx| {
            on_toggle_file(toggle_doc.as_ref(), window, cx);
        })
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_1p5()
                .min_w_0()
                .flex_1()
                .child(
                    Icon::new(chevron)
                        .xsmall()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .truncate()
                        .child(doc_id),
                ),
        )
        .when(total > 0, |el| {
            el.child(
                div()
                    .text_xs()
                    .text_color(count_color)
                    .child(total.to_string()),
            )
        })
}

pub(super) fn render_diagnostic_row(
    row: DiagnosticRow,
    on_send: Option<DiagnosticSendCb>,
    on_jump: DiagnosticJumpCb,
    cx: &App,
) -> impl IntoElement {
    let (icon, color) = match row.severity {
        Severity::Error => (LucideIcon::CircleX, cx.theme().danger),
        Severity::Warning => (LucideIcon::TriangleAlert, cx.theme().warning),
        Severity::Info => (LucideIcon::Info, cx.theme().info),
        Severity::Hint => (LucideIcon::CircleDot, cx.theme().muted_foreground),
    };
    let source_label = source_badge_label(row.source);
    let formatted = format_diagnostic_row(&row);
    let copy_text = formatted.clone();
    let row_id = row.id.clone();
    let jump_doc = row.doc_id.clone();
    let jump_line = row.line;
    let jump_col = row.col;
    let line_col = format!("{}:{}", row.line, row.col);

    div()
        .id(ElementId::Name(row.id))
        .group("diag-row")
        .w_full()
        .h(px(26.0))
        .h_flex()
        .items_center()
        .justify_between()
        .gap_3()
        .pl_7()
        .pr_3()
        .cursor_pointer()
        .hover(|style| style.bg(cx.theme().secondary.opacity(0.45)))
        .on_click(move |_, window, cx| {
            on_jump(jump_doc.as_ref(), jump_line, jump_col, window, cx);
        })
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_1()
                .child(Icon::new(icon).xsmall().text_color(color))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .truncate()
                        .child(row.message),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground.opacity(0.7))
                        .opacity(0.0)
                        .group_hover("diag-row", |style| style.opacity(1.0))
                        .child(if row.code.is_empty() {
                            SharedString::from(source_label)
                        } else {
                            SharedString::from(format!("{source_label} · {}", row.code))
                        }),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_1()
                .flex_shrink_0()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_0p5()
                        .opacity(0.0)
                        .group_hover("diag-row", |style| style.opacity(1.0))
                        .child(
                            Button::new(ElementId::Name(format!("diag-copy-{row_id}").into()))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::Copy).xsmall())
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_text.clone(),
                                    ));
                                }),
                        )
                        .child(
                            Button::new(ElementId::Name(format!("diag-send-{row_id}").into()))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::Sparkles).xsmall())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    if let Some(cb) = &on_send {
                                        cb(formatted.clone(), window, cx);
                                    }
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground.opacity(0.75))
                        .child(line_col),
                ),
        )
}
