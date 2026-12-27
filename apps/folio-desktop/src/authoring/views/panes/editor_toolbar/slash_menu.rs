use super::is_typst_doc;
use folio_kernel::DocumentId;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, App, Entity, EntityInputHandler as _, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Styled as _, anchored, div, point, px,
};
use std::ops::Range;

pub(super) struct SlashSnippet {
    pub command: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub icon: LucideIcon,
    pub markdown_body: &'static str,
    pub typst_body: &'static str,
}

pub(super) const SLASH_SNIPPETS: &[SlashSnippet] = &[
    SlashSnippet {
        command: "tabla",
        title: "Tabla simple",
        subtitle: "Markdown estándar",
        icon: LucideIcon::Table,
        markdown_body: "| Columna 1 | Columna 2 | Columna 3 |\n| :--- | :--- | :--- |\n| Dato 1 | Dato 2 | Dato 3 |\n\n: Título de la tabla {#tbl:tabla}\n",
        typst_body: "#figure(\n  table(\n    columns: 3,\n    [Columna 1], [Columna 2], [Columna 3],\n    [Dato 1], [Dato 2], [Dato 3],\n  ),\n  caption: [Título de la tabla],\n) <tbl:tabla>\n",
    },
    SlashSnippet {
        command: "tabla-typst",
        title: "Tabla con celdas combinadas",
        subtitle: "Bloque Typst",
        icon: LucideIcon::Grid2x2,
        markdown_body: "```{=typst}\n#figure(\n  table(\n    columns: 3,\n    table.cell(colspan: 2)[Encabezado combinado], [Columna 3],\n    [Dato A], [Dato B], [Dato C],\n  ),\n  caption: [Tabla avanzada],\n)\n```\n",
        typst_body: "#figure(\n  table(\n    columns: 3,\n    table.cell(colspan: 2)[Encabezado combinado], [Columna 3],\n    [Dato A], [Dato B], [Dato C],\n  ),\n  caption: [Tabla avanzada],\n)\n",
    },
    SlashSnippet {
        command: "figura",
        title: "Figura de assets/",
        subtitle: "Imagen con título y referencia",
        icon: LucideIcon::Image,
        markdown_body: "![Descripción de la figura](assets/figura.png){#fig:figura width=80%}\n",
        typst_body: "#figure(\n  image(\"assets/figura.png\", width: 80%),\n  caption: [Descripción de la figura],\n) <fig:figura>\n",
    },
    SlashSnippet {
        command: "ecuacion",
        title: "Ecuación matemática",
        subtitle: "Bloque LaTeX / Typst",
        icon: LucideIcon::Sigma,
        markdown_body: "$$\ny = \\beta_0 + \\beta_1 x + \\varepsilon\n$$\n",
        typst_body: "$ y = beta_0 + beta_1 x + epsilon $\n",
    },
    SlashSnippet {
        command: "diagrama",
        title: "Diagrama Mermaid",
        subtitle: "Flujo o secuencia",
        icon: LucideIcon::GitFork,
        markdown_body: "```mermaid\nflowchart LR\n  A[Inicio] --> B[Proceso]\n  B --> C[Resultado]\n```\n",
        typst_body: "// Inserta una figura generada en assets/\n#figure(image(\"assets/diagrama.svg\"), caption: [Diagrama])\n",
    },
];

/// Renders an inline `/` slash-command popover anchored below the editor cursor.
pub(in crate::authoring::views::panes) fn render_editor_slash_popover(
    doc_id: &DocumentId,
    editor: &Entity<EditorState>,
    cx: &App,
) -> Option<AnyElement> {
    let editor_ref = editor.read(cx);
    let cursor_pos = editor_ref.cursor_position();
    let cursor_off = editor_ref.cursor();
    let text_str = editor_ref.text().to_string();
    let line_start = text_str[..cursor_off.min(text_str.len())]
        .rfind('\n')
        .map_or(0, |p| p + 1);
    let before_cursor = text_str.get(line_start..cursor_off.min(text_str.len()))?;
    let trimmed = before_cursor.trim_start();
    let query = trimmed.strip_prefix('/')?;
    if query.contains(char::is_whitespace) || query.len() > 24 {
        return None;
    }

    let query_lc = query.to_lowercase();
    let matches: Vec<&SlashSnippet> = SLASH_SNIPPETS
        .iter()
        .filter(|item| {
            query_lc.is_empty()
                || item.command.contains(&query_lc)
                || item.title.to_lowercase().contains(&query_lc)
        })
        .collect();
    if matches.is_empty() {
        return None;
    }

    let slash_byte_start = line_start + (before_cursor.len() - trimmed.len());
    let utf16_start = text_str[..slash_byte_start].encode_utf16().count();
    let utf16_end = text_str[..cursor_off.min(text_str.len())]
        .encode_utf16()
        .count();
    let utf16_range: Range<usize> = utf16_start..utf16_end;

    let line_end_off = editor_ref.text().line_end_offset(cursor_pos.line as usize);
    let anchor_off = slash_byte_start.min(line_end_off);
    let anchor_bounds = editor_ref.range_to_bounds(&(anchor_off..anchor_off))?;
    let line_h = editor_ref.line_height().unwrap_or(px(20.0));
    let is_typst = is_typst_doc(doc_id.as_str());

    let card = build_slash_popover_card(matches, utf16_range, is_typst, editor, cx);

    Some(
        anchored()
            .position(point(
                anchor_bounds.origin.x,
                anchor_bounds.origin.y + line_h + px(4.0),
            ))
            .anchor(gpui_kit::Anchor::TopLeft)
            .child(card)
            .into_any_element(),
    )
}

fn build_slash_popover_card(
    matches: Vec<&SlashSnippet>,
    utf16_range: Range<usize>,
    is_typst: bool,
    editor: &Entity<EditorState>,
    cx: &App,
) -> impl IntoElement {
    let mut card = div()
        .id("editor-slash-command-popover")
        .w(px(290.0))
        .p_1p5()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover)
        .shadow_lg()
        .v_flex()
        .gap_0p5()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

    for (ix, item) in matches.into_iter().enumerate() {
        let ed = editor.clone();
        let range = utf16_range.clone();
        let body = if is_typst {
            item.typst_body
        } else {
            item.markdown_body
        };
        card = card.child(
            ListItem::new(("editor-slash-item", ix))
                .rounded(cx.theme().radius)
                .px_2()
                .py_1p5()
                .on_click(move |_, window, cx| {
                    ed.update(cx, |state, cx| {
                        state.replace_text_in_range(Some(range.clone()), body, window, cx);
                    });
                })
                .child(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(26.0))
                                .rounded(cx.theme().radius)
                                .bg(cx.theme().secondary)
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .child(
                                    Icon::new(item.icon)
                                        .xsmall()
                                        .text_color(cx.theme().foreground),
                                ),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .v_flex()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(cx.theme().foreground)
                                        .truncate()
                                        .child(item.title),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(item.subtitle),
                                ),
                        ),
                ),
        );
    }
    card
}
