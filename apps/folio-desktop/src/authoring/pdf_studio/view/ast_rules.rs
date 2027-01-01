//! Generic, project-agnostic interactive controls rendered from `typst-syntax` AST rules.

use std::rc::Rc;

use folio_authoring::typst::{StyleArgKind, StyleSetRule};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};

use super::super::model::PdfStudioState;

/// Callback invoked when a generic AST rule argument is edited in the Style Studio draft.
pub type AstOverrideCb = Rc<dyn Fn(usize, usize, String, &mut Window, &mut App) + 'static>;

fn split_numeric_unit(raw: &str) -> Option<(f32, &str)> {
    let trimmed = raw.trim();
    let split_idx = trimmed
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(trimmed.len());
    let num_str = &trimmed[..split_idx];
    let unit = trimmed[split_idx..].trim();
    let value = num_str.parse::<f32>().ok()?;
    value.is_finite().then_some((value, unit))
}

fn step_for_unit(unit: &str) -> f32 {
    match unit {
        "pt" => 0.5,
        "cm" | "mm" | "em" => 0.1,
        "%" => 5.0,
        _ => 1.0,
    }
}

fn format_numeric_with_unit(value: f32, unit: &str) -> String {
    let clamped = value.max(0.0);
    let rounded = match unit {
        "pt" => format!("{clamped:.1}"),
        "cm" | "mm" | "em" => format!("{clamped:.2}"),
        "%" => format!("{clamped:.0}"),
        _ => format!("{clamped:.1}"),
    };
    let clean = rounded.trim_end_matches('0').trim_end_matches('.');
    format!("{clean}{unit}")
}

/// Renders all discovered `set` rules and custom `#block()` definitions as interactive cards.
#[expect(clippy::too_many_lines)]
pub(super) fn render_ast_rules_overview(
    state: &PdfStudioState,
    on_override: &AstOverrideCb,
    cx: &App,
) -> Option<AnyElement> {
    if state.style_ast.set_rules.is_empty() && state.style_ast.blocks.is_empty() {
        return None;
    }

    let mut sections = div().w_full().v_flex().gap_2p5();

    if !state.style_ast.set_rules.is_empty() {
        let mut grid = div().w_full().h_flex().flex_wrap().gap_2p5();
        for (rule_idx, rule) in state.style_ast.set_rules.iter().enumerate() {
            grid = grid.child(render_single_rule_card(state, rule_idx, rule, on_override, cx));
        }
        sections = sections.child(grid);
    }

    if !state.style_ast.blocks.is_empty() {
        let mut blocks_wrap = div().w_full().h_flex().flex_wrap().gap_1p5();
        for block in &state.style_ast.blocks {
            blocks_wrap = blocks_wrap.child(
                div()
                    .px_2()
                    .py_1()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary.opacity(0.6))
                    .text_xs()
                    .text_color(cx.theme().foreground)
                    .child(SharedString::from(format!("#{}()", block.name))),
            );
        }
        sections = sections.child(
            div()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child("Template blocks"),
                )
                .child(blocks_wrap),
        );
    }

    Some(sections.into_any_element())
}

fn render_single_rule_card(
    state: &PdfStudioState,
    rule_idx: usize,
    rule: &StyleSetRule,
    on_override: &AstOverrideCb,
    cx: &App,
) -> AnyElement {
    let heading = match &rule.show_selector {
        Some(sel) => format!("show {sel}: set {}", rule.target),
        None => format!("set {}", rule.target),
    };

    let mut args_col = div().w_full().v_flex().gap_1p5();
    for (arg_idx, arg) in rule.args.iter().enumerate() {
        let start = arg.value_range.start;
        let end = arg.value_range.end;
        let current_value = state
            .style_overrides
            .get(&start)
            .map_or_else(|| arg.value.clone(), |(_, repl)| repl.clone());
        let id_prefix = format!("ast-rule-{rule_idx}-{arg_idx}");

        let control: AnyElement = match arg.kind {
            StyleArgKind::Bool => {
                let checked = current_value.trim() == "true";
                let cb = Rc::clone(on_override);
                Switch::new(ElementId::Name(id_prefix.into()))
                    .xsmall()
                    .checked(checked)
                    .on_click(move |next, win, app| {
                        let repl = if *next { "true" } else { "false" }.to_owned();
                        cb(start, end, repl, win, app);
                    })
                    .into_any_element()
            }
            StyleArgKind::LengthOrNumber => {
                if let Some((num, unit)) = split_numeric_unit(&current_value) {
                    let step = step_for_unit(unit);
                    let dec_val = format_numeric_with_unit(num - step, unit);
                    let inc_val = format_numeric_with_unit(num + step, unit);
                    let cb_dec = Rc::clone(on_override);
                    let cb_inc = Rc::clone(on_override);
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new(ElementId::Name(format!("{id_prefix}-dec").into()))
                                .ghost()
                                .xsmall()
                                .icon(LucideIcon::Minus)
                                .on_click(move |_, win, app| {
                                    cb_dec(start, end, dec_val.clone(), win, app);
                                }),
                        )
                        .child(
                            div()
                                .min_w(px(46.0))
                                .text_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground)
                                .child(SharedString::from(current_value)),
                        )
                        .child(
                            Button::new(ElementId::Name(format!("{id_prefix}-inc").into()))
                                .ghost()
                                .xsmall()
                                .icon(LucideIcon::Plus)
                                .on_click(move |_, win, app| {
                                    cb_inc(start, end, inc_val.clone(), win, app);
                                }),
                        )
                        .into_any_element()
                } else {
                    render_readonly_pill(current_value, cx)
                }
            }
            StyleArgKind::String | StyleArgKind::Color => render_readonly_pill(current_value, cx),
            StyleArgKind::Expression => render_readonly_pill("custom".to_owned(), cx),
        };

        args_col = args_col.child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(SharedString::from(arg.name.clone())),
                )
                .child(control),
        );
    }

    div()
        .flex_1()
        .min_w(px(220.0))
        .v_flex()
        .gap_2()
        .p_3()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .truncate()
                .child(SharedString::from(heading)),
        )
        .child(args_col)
        .into_any_element()
}

fn render_readonly_pill(text: String, cx: &App) -> AnyElement {
    div()
        .px_2()
        .py_0p5()
        .rounded(cx.theme().radius)
        .bg(cx.theme().secondary)
        .text_size(px(10.0))
        .text_color(cx.theme().muted_foreground)
        .max_w(px(150.0))
        .truncate()
        .child(SharedString::from(text))
        .into_any_element()
}
