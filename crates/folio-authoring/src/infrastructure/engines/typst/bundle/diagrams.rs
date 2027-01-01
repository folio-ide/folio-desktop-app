//! Shared offline Mermaid (`merman`) and PlantUML (`plantuml-core`) SVG rendering,
//! figure attribute parsing, Pandoc protection, and live diagnostics.

use std::fmt::Write as _;

use folio_kernel::i18n::LocalizedMessage;
use folio_kernel::{
    Diagnostic, DiagnosticCode, DiagnosticSource, DocumentId, Severity, SourceSpan,
};

use super::figures::{FigureAttrs, normalize_typst_length, parse_figure_attrs};
use super::markdown_inline::format_inline_typst;

/// Supported text-based diagram engines rendered offline in Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDiagramKind {
    /// Mermaid diagram rendered via `merman`.
    Mermaid,
    /// PlantUML diagram rendered via `plantuml-core`.
    PlantUml,
}

impl TextDiagramKind {
    /// Detects diagram kind from a fenced code-block language token.
    #[must_use]
    pub fn from_lang(lang: &str) -> Option<Self> {
        if lang.eq_ignore_ascii_case("mermaid") {
            Some(Self::Mermaid)
        } else if lang.eq_ignore_ascii_case("plantuml") || lang.eq_ignore_ascii_case("puml") {
            Some(Self::PlantUml)
        } else {
            None
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Mermaid => "Mermaid",
            Self::PlantUml => "PlantUML",
        }
    }
}

/// Parses optional figure attributes from a fenced diagram header (`{caption="..." width="60%" #fig-id}`)
/// as well as leading Quarto/Mermaid directive lines (`#| fig-cap: ...`, `%%| fig-cap: ...`).
#[must_use]
pub fn parse_diagram_attrs_and_body(info: &str, raw_body: &str) -> (FigureAttrs, String) {
    let mut attrs = FigureAttrs::default();
    if let Some(brace_start) = info.find('{')
        && let Some(brace_end) = info[brace_start..].rfind('}')
    {
        let raw_attrs = &info[brace_start..=brace_start + brace_end];
        let normalized_raw = raw_attrs
            .replace("fig-cap=", "caption=")
            .replace("title=", "caption=")
            .replace("fig-width=", "width=");
        attrs = parse_figure_attrs(&normalized_raw);
    }

    let mut clean_lines = Vec::new();
    let mut in_header = true;
    for line in raw_body.lines() {
        let trimmed = line.trim();
        if in_header && (trimmed.starts_with("#|") || trimmed.starts_with("%%|")) {
            let directive = trimmed
                .trim_start_matches("#|")
                .trim_start_matches("%%|")
                .trim();
            if let Some((key, val)) = directive.split_once(':') {
                let v = val.trim().trim_matches('"').trim_matches('\'').to_owned();
                match key.trim() {
                    "fig-cap" | "caption" | "title" if !v.is_empty() => attrs.caption = Some(v),
                    "fig-width" | "width" if !v.is_empty() => {
                        attrs.width = Some(normalize_typst_length(&v));
                    }
                    "label" | "id" if !v.is_empty() => {
                        attrs.label = Some(v.trim_start_matches('#').to_owned());
                    }
                    _ => {}
                }
                continue;
            }
        }
        in_header = false;
        clean_lines.push(line);
    }

    (attrs, clean_lines.join("\n"))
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
/// (when caption/label is present) or centered `#image(...)`, or a visible error card if parsing fails.
#[must_use]
pub fn render_typst_inline_diagram_with_attrs(
    kind: TextDiagramKind,
    source: &str,
    attrs: &FigureAttrs,
) -> String {
    match render_text_diagram_svg(kind, source) {
        Ok(svg) => {
            let escaped = svg.replace('\\', "\\\\").replace('"', "\\\"");
            let width = attrs.width.as_deref().unwrap_or("88%");
            let mut out = String::with_capacity(escaped.len() + 128);
            if attrs.caption.is_some() || attrs.label.is_some() {
                if let Some(cap) = &attrs.caption {
                    let cap_typst = format_inline_typst(cap);
                    let _ = write!(
                        out,
                        "#figure(image(bytes(\"{escaped}\"), width: {width}), caption: [{cap_typst}])"
                    );
                } else {
                    let _ = write!(
                        out,
                        "#figure(image(bytes(\"{escaped}\"), width: {width}))"
                    );
                }
                if let Some(lbl) = &attrs.label {
                    let _ = writeln!(out, " <{lbl}>");
                } else {
                    out.push('\n');
                }
            } else {
                let _ = writeln!(
                    out,
                    "#align(center)[#image(bytes(\"{escaped}\"), width: {width})]"
                );
            }
            out
        }
        Err(err) => {
            let safe = err.replace('\\', "\\\\").replace(['[', ']', '#', '$'], " ");
            format!(
                "#block(fill: rgb(\"#fee2e2\"), stroke: rgb(\"#ef4444\"), inset: 8pt, radius: 4pt)[#text(fill: rgb(\"#991b1b\"))[{safe}]]\n"
            )
        }
    }
}

/// Replaces fenced `mermaid` / `plantuml` blocks with raw Typst placeholder tokens before
/// invoking Pandoc so diagrams are preserved with captions, widths, and labels.
#[must_use]
pub(super) fn protect_diagrams_for_pandoc(markdown: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = String::with_capacity(markdown.len());
    let mut replacements = Vec::new();
    let mut idx = 0;

    while idx < lines.len() {
        let trimmed = lines[idx].trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let info = rest.trim();
            let lang = info
                .split(|c: char| c.is_whitespace() || c == '{')
                .next()
                .unwrap_or("");
            if let Some(kind) = TextDiagramKind::from_lang(lang) {
                let mut body = Vec::new();
                idx += 1;
                while idx < lines.len() && !lines[idx].trim_start().starts_with("```") {
                    body.push(lines[idx]);
                    idx += 1;
                }
                if idx < lines.len() {
                    idx += 1;
                }
                let (attrs, clean_body) = parse_diagram_attrs_and_body(info, &body.join("\n"));
                let typst = render_typst_inline_diagram_with_attrs(kind, &clean_body, &attrs);
                let token = format!("FOLIODIAGRAMTOKEN{}END", replacements.len());
                replacements.push(typst);
                let _ = writeln!(out, "\n```{{=typst}}\n{token}\n```\n");
                continue;
            }
        }
        out.push_str(lines[idx]);
        out.push('\n');
        idx += 1;
    }
    (out, replacements)
}

/// Restores protected diagram Typst blocks after Pandoc conversion.
#[must_use]
pub(super) fn restore_diagrams_from_pandoc(mut typst: String, replacements: &[String]) -> String {
    for (idx, rendered) in replacements.iter().enumerate() {
        let token = format!("FOLIODIAGRAMTOKEN{idx}END");
        if typst.contains(&token) {
            typst = typst.replace(&token, rendered.trim_end());
        }
    }
    typst
}

/// Scans `content` for fenced `mermaid` and `plantuml` blocks and emits [`Diagnostic`]s
/// with exact document location for any block that fails to parse/render.
#[must_use]
pub fn collect_diagram_diagnostics(doc_id: &DocumentId, content: &str) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut byte_offset = 0usize;
    let mut idx = 0usize;

    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let info = rest.trim();
            let lang = info
                .split(|c: char| c.is_whitespace() || c == '{')
                .next()
                .unwrap_or("");
            if let Some(kind) = TextDiagramKind::from_lang(lang) {
                let start_line = idx;
                let start_offset = byte_offset;
                let mut body = Vec::new();
                idx += 1;
                byte_offset += line.len() + 1;
                while idx < lines.len() && !lines[idx].trim_start().starts_with("```") {
                    body.push(lines[idx]);
                    byte_offset += lines[idx].len() + 1;
                    idx += 1;
                }
                if idx < lines.len() {
                    byte_offset += lines[idx].len() + 1;
                    idx += 1;
                }
                let (_, clean_body) = parse_diagram_attrs_and_body(info, &body.join("\n"));
                if let Err(err) = render_text_diagram_svg(kind, &clean_body) {
                    let msg = format!("{} (line {}): {err}", kind.label(), start_line + 1);
                    let span = SourceSpan::new(
                        start_offset,
                        (start_offset + line.len()).min(content.len()),
                    );
                    let code = match kind {
                        TextDiagramKind::Mermaid => DiagnosticCode::from_static("diagram.mermaid"),
                        TextDiagramKind::PlantUml => {
                            DiagnosticCode::from_static("diagram.plantuml")
                        }
                    };
                    diags.push(Diagnostic::new(
                        doc_id.clone(),
                        span,
                        Severity::Error,
                        DiagnosticSource::Analyzer,
                        code,
                        LocalizedMessage::new(msg),
                    ));
                }
                continue;
            }
        }
        byte_offset += line.len() + 1;
        idx += 1;
    }
    diags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diagram_attrs_and_emits_typst_figure_with_caption_and_label() {
        let (attrs, body) = parse_diagram_attrs_and_body(
            r#"mermaid {caption="Flujo de datos" width="60%" #fig-flujo}"#,
            "flowchart LR\n  A --> B",
        );
        assert_eq!(attrs.caption.as_deref(), Some("Flujo de datos"));
        assert_eq!(attrs.width.as_deref(), Some("60%"));
        assert_eq!(attrs.label.as_deref(), Some("fig-flujo"));
        let typst = render_typst_inline_diagram_with_attrs(TextDiagramKind::Mermaid, &body, &attrs);
        assert!(typst.contains("#figure(image(bytes("));
        assert!(typst.contains("width: 60%"));
        assert!(typst.contains("caption: [Flujo de datos]"));
        assert!(typst.contains("<fig-flujo>"));
    }

    #[test]
    fn collects_diagnostic_with_line_for_invalid_mermaid() {
        let doc = DocumentId::from_path(std::path::Path::new("01-intro.md"));
        let md = "# Intro\n\n```mermaid\nthis is not valid mermaid syntax ???\n```\n";
        let diags = collect_diagram_diagnostics(&doc, md);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].span().start() > 0);
        assert_eq!(diags[0].severity(), Severity::Error);
    }
}
