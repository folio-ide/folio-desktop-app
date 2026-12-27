//! Home section views split by domain responsibility (Projects, Styles, Agents).

mod agents;
mod projects;
mod styles;

use super::super::*;
use gpui_kit::component::Icon;

pub(super) fn render_section_header(
    title: SharedString,
    right: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    div()
        .h_flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child(title),
        )
        .child(right)
}


pub(super) fn render_section_row(
    title: String,
    subtitle: String,
    checked: bool,
    cx: &App,
) -> impl IntoElement {
    div()
        .w_full()
        .h_flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .v_flex()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(subtitle),
                ),
        )
        .child(Icon::new(if checked { IconName::Check } else { IconName::ChevronRight }).small())
}

