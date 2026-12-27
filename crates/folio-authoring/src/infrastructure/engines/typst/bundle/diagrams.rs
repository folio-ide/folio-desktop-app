//! Shared offline Mermaid (`merman`) and PlantUML (`plantuml-core`) SVG rendering.

use std::fmt::Write as _;

/// Supported text-based diagram engines rendered offline in Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDiagramKind {
    /// Mermaid diagram rendered via `merman`.
    Mermaid,
    /// PlantUML diagram rendered via `plantuml-core`.
    PlantUml,
}

/// Renders a Mermaid or PlantUML source string into an SVG document completely offline.
///
/// # Errors
///
/// Returns an error description if the underlying diagram engine fails to parse or render.
pub fn render_text_diagram_svg(kind: TextDiagramKind, source: &str) -> Result<String, String> {
    match kind {
        TextDiagramKind::Mermaid => merman::Renderer::new()
            .render_svg(source)
            .map(|out| out.svg().to_owned())
            .map_err(|e| format!("Mermaid render error: {e}")),
        TextDiagramKind::PlantUml => {
            plantuml_core::render(source).map_err(|e| format!("PlantUML render error: {e}"))
        }
    }
}

/// Renders a fenced `mermaid` or `plantuml` block into Typst `#figure(image(bytes(...)))`
/// (or a visible fallback block if parsing fails).
#[must_use]
pub fn render_typst_inline_diagram(kind: TextDiagramKind, source: &str) -> String {
    match render_text_diagram_svg(kind, source) {
        Ok(svg) => {
            let escaped = svg.replace('\\', "\\\\").replace('"', "\\\"");
            let mut out = String::with_capacity(escaped.len() + 64);
            let _ = writeln!(
                out,
                "#align(center)[#image(bytes(\"{escaped}\"), width: 88%)]"
            );
            out
        }
        Err(err) => {
            let safe = err.replace('\\', "\\\\").replace(['[', ']', '#', '$'], " ");
            format!("#block(fill: rgb(\"#fee2e2\"), inset: 8pt, radius: 4pt)[#text(fill: rgb(\"#991b1b\"))[{safe}]]\n")
        }
    }
}
