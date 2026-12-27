//! Editor sub-bar (breadcrumb + format/insert toolbar) and inline slash-command menu.

mod formatting;
mod slash_menu;

pub(super) use slash_menu::render_editor_slash_popover;

use formatting::{
    FormatAction, apply_format_action, is_inline_wrap_active, is_line_prefix_active,
    is_link_active,
};
use slash_menu::SLASH_SNIPPETS;

use folio_kernel::DocumentId;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::EditorState;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    App, ClickEvent, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

pub(super) fn is_typst_doc(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("typ"))
}

/// Renders the breadcrumb + quick formatting/insert toolbar above the active editor.
pub(super) fn render_editor_subbar(
    doc_id: &DocumentId,
    editor: &Entity<EditorState>,
    cx: &App,
) -> impl IntoElement {
    let raw_rel = doc_id.as_str().replace('\\', "/");
    let is_typst = is_typst_doc(&raw_rel);
    let breadcrumb = render_editor_breadcrumb(&raw_rel, cx);
    let toolbar = render_editor_format_toolbar(is_typst, editor, cx);

    div()
        .w_full()
        .h(px(34.0))
        .px_3()
        .border_b_1()
        .border_color(cx.theme().border.opacity(0.7))
        .bg(cx.theme().background)
        .h_flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(breadcrumb)
        .child(toolbar)
}

fn render_editor_breadcrumb(raw_rel: &str, cx: &App) -> impl IntoElement {
    let parts: Vec<String> = raw_rel
        .split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let mut breadcrumb = div().h_flex().items_center().gap_1().min_w_0().flex_1();
    let total = parts.len();
    for (ix, seg) in parts.into_iter().enumerate() {
        let is_last = ix + 1 == total;
        if ix > 0 {
            breadcrumb = breadcrumb.child(
                Icon::new(LucideIcon::ChevronRight)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        breadcrumb = breadcrumb.child(
            div()
                .text_xs()
                .when(is_last, |el| el.font_weight(FontWeight::MEDIUM))
                .text_color(if is_last {
                    cx.theme().foreground
                } else {
                    cx.theme().muted_foreground
                })
                .truncate()
                .child(SharedString::from(seg)),
        );
    }
    breadcrumb
}

fn render_editor_format_toolbar(
    is_typst: bool,
    editor: &Entity<EditorState>,
    cx: &App,
) -> impl IntoElement {
    let (bold_open, bold_close) = if is_typst { ("*", "*") } else { ("**", "**") };
    let (italic_open, italic_close) = if is_typst { ("_", "_") } else { ("*", "*") };
    let heading_prefix = if is_typst { "= " } else { "# " };
    let list_prefix = "- ";

    let ed_ref = editor.read(cx);
    let text = ed_ref.text().to_string();
    let sel = ed_ref.selected_range();

    let heading_active = is_line_prefix_active(&text, sel.clone(), heading_prefix);
    let bold_active = is_inline_wrap_active(&text, sel.clone(), bold_open, bold_close).is_some();
    let italic_active = !bold_active
        && is_inline_wrap_active(&text, sel.clone(), italic_open, italic_close).is_some();
    let link_active = is_link_active(&text, sel.clone(), is_typst).is_some();
    let list_active = is_line_prefix_active(&text, sel, list_prefix);

    let table_snip = if is_typst {
        SLASH_SNIPPETS[0].typst_body
    } else {
        SLASH_SNIPPETS[0].markdown_body
    };
    let math_snip = if is_typst {
        SLASH_SNIPPETS[3].typst_body
    } else {
        SLASH_SNIPPETS[3].markdown_body
    };
    let diagram_snip = if is_typst {
        SLASH_SNIPPETS[4].typst_body
    } else {
        SLASH_SNIPPETS[4].markdown_body
    };

    div()
        .h_flex()
        .items_center()
        .gap_0p5()
        .flex_shrink_0()
        .child(format_toggle_btn(
            "ed-fmt-h1",
            None,
            Some("H1"),
            heading_active,
            is_typst,
            FormatAction::Heading,
            editor,
        ))
        .child(format_toggle_btn(
            "ed-fmt-bold",
            Some(LucideIcon::Bold),
            None,
            bold_active,
            is_typst,
            FormatAction::Bold,
            editor,
        ))
        .child(format_toggle_btn(
            "ed-fmt-italic",
            Some(LucideIcon::Italic),
            None,
            italic_active,
            is_typst,
            FormatAction::Italic,
            editor,
        ))
        .child(format_toggle_btn(
            "ed-fmt-link",
            Some(LucideIcon::Link),
            None,
            link_active,
            is_typst,
            FormatAction::Link,
            editor,
        ))
        .child(format_toggle_btn(
            "ed-fmt-list",
            Some(LucideIcon::List),
            None,
            list_active,
            is_typst,
            FormatAction::List,
            editor,
        ))
        .child(quick_insert_btn(
            "ed-fmt-table",
            Some(LucideIcon::Table),
            None,
            table_snip,
            editor,
        ))
        .child(quick_insert_btn(
            "ed-fmt-math",
            Some(LucideIcon::Sigma),
            None,
            math_snip,
            editor,
        ))
        .child(quick_insert_btn(
            "ed-fmt-diagram",
            Some(LucideIcon::GitFork),
            None,
            diagram_snip,
            editor,
        ))
}

fn format_toggle_btn(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: Option<&'static str>,
    active: bool,
    is_typst: bool,
    action: FormatAction,
    editor: &Entity<EditorState>,
) -> impl IntoElement {
    let ed = editor.clone();
    let btn = Button::new(id).xsmall();
    let mut btn = if active { btn.primary() } else { btn.ghost() };
    if let Some(ic) = icon {
        btn = btn.icon(ic);
    }
    if let Some(lbl) = label {
        btn = btn.label(lbl);
    }
    btn.on_click(move |_: &ClickEvent, window, cx| {
        ed.update(cx, |state, cx| {
            let text = state.text().to_string();
            let sel = state.selected_range();
            let (new_text, new_sel) = apply_format_action(&text, sel, is_typst, action);
            state.replace_all(new_text, window, cx);
            state.set_selections(vec![(new_sel, false)], cx);
            cx.notify();
        });
    })
}

fn quick_insert_btn(
    id: &'static str,
    icon: Option<LucideIcon>,
    label: Option<&'static str>,
    snippet: &'static str,
    editor: &Entity<EditorState>,
) -> impl IntoElement {
    let ed = editor.clone();
    let mut btn = Button::new(id).ghost().xsmall();
    if let Some(ic) = icon {
        btn = btn.icon(ic);
    }
    if let Some(lbl) = label {
        btn = btn.label(lbl);
    }
    btn.on_click(move |_: &ClickEvent, window, cx| {
        ed.update(cx, |state, cx| {
            state.insert(snippet, window, cx);
        });
    })
}
