//! Native `gpui-kit` [`MarkdownPlugin`] that renders inline `file://` links
//! as clickable file chips directly inside `TextView::markdown` paragraphs.

use std::path::Path;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::messages::queue_pending_file_link;

#[derive(Debug, Clone)]
struct FileChipData {
    url: String,
    label: String,
}

/// Formats a `file://` URL into a concise chip label (e.g. `style.typ` or `style.typ:15`).
#[must_use]
fn chip_label_from_url(url: &str) -> String {
    let stripped = url.trim().trim_start_matches("file://");
    let (path_part, line_suffix) = if let Some((p, frag)) = stripped.split_once("#L") {
        let line = frag.split('-').next().filter(|s| !s.is_empty());
        (p, line.map(|l| format!(":{l}")))
    } else {
        (stripped, None)
    };
    let decoded = path_part.replace("%20", " ");
    let name = Path::new(&decoded)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&decoded);
    match line_suffix {
        Some(suf) => format!("{name}{suf}"),
        None => name.to_owned(),
    }
}

/// Renders inline `file://` Markdown links as native interactive Folio file chips.
pub(super) struct FileChipMarkdownPlugin;

impl MarkdownPlugin for FileChipMarkdownPlugin {
    fn name(&self) -> &'static str {
        "folio_file_chip"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Link(link) = node else {
            return None;
        };
        if !link.url.starts_with("file://") {
            return None;
        }
        let label = chip_label_from_url(&link.url);
        let data = FileChipData {
            url: link.url.clone(),
            label: label.clone(),
        };
        Some(
            MarkdownNode::new(self.name(), data)
                .text(SharedString::from(label.clone()))
                .accessibility_label(SharedString::from(format!("Open {label}"))),
        )
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let data = node.data::<FileChipData>()?;
        let url = data.url.clone();
        let label = data.label.clone();
        let id_hash = format!("md-file-chip-{}-{label}", url.len());

        let chip = div()
            .id(ElementId::Name(id_hash.into()))
            .h_flex()
            .items_center()
            .gap_1()
            .px_1p5()
            .py(px(1.0))
            .rounded(cx.theme().radius)
            .bg(cx.theme().secondary.opacity(0.65))
            .border_1()
            .border_color(cx.theme().border.opacity(0.55))
            .text_xs()
            .text_color(cx.theme().foreground.opacity(0.92))
            .cursor_pointer()
            .hover(|s| {
                s.bg(cx.theme().secondary)
                    .border_color(cx.theme().primary.opacity(0.55))
            })
            .on_click(move |_, _, app| {
                app.stop_propagation();
                queue_pending_file_link(url.clone());
                app.refresh_windows();
            })
            .child(
                Icon::new(LucideIcon::FileText)
                    .xsmall()
                    .text_color(cx.theme().primary.opacity(0.85)),
            )
            .child(label);

        Some(InlineElement::new(chip).with_baseline(px(13.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::chip_label_from_url;

    #[test]
    fn formats_file_urls_with_and_without_line_numbers() {
        assert_eq!(
            chip_label_from_url("file:///repo/typst/templates/style.typ"),
            "style.typ"
        );
        assert_eq!(
            chip_label_from_url("file:///repo/templates/style.typ#L15-L20"),
            "style.typ:15"
        );
        assert_eq!(
            chip_label_from_url("file:///repo/my%20doc.md"),
            "my doc.md"
        );
    }
}
