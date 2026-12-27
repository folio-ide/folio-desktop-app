//! Typst `#figure` composition for Markdown images, tables, subfigures, captions, notes, and
//! `@fig:` / `@tbl:` cross-references.

use std::fmt::Write as _;
use std::path::Path;

use folio_kernel::WorkspaceFileResolver;

use super::paths::resolve_image_path;

/// Parsed attributes from `{#id width=80% note="..."}` or `::: figures { ... }`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FigureAttrs {
    pub label: Option<String>,
    pub width: Option<String>,
    pub caption: Option<String>,
    pub note: Option<String>,
}

/// Parses Pandoc/Quarto-style attribute blocks `{#fig:id width=80% caption="..." note="..."}`.
#[must_use]
pub fn parse_figure_attrs(raw: &str) -> FigureAttrs {
    let mut attrs = FigureAttrs::default();
    let inner = raw
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(raw)
        .trim();

    let tokens = split_attr_tokens(inner);
    for tok in tokens {
        if let Some(id) = tok.strip_prefix('#') {
            if !id.is_empty() {
                attrs.label = Some(id.to_owned());
            }
        } else if let Some((k, v)) = tok.split_once('=') {
            let val = v.trim_matches('"').trim_matches('\'').to_owned();
            match k.trim() {
                "width" => attrs.width = Some(normalize_typst_length(&val)),
                "caption" => attrs.caption = Some(val),
                "note" => attrs.note = Some(val),
                _ => {}
            }
        }
    }
    attrs
}

fn split_attr_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';

    for ch in input.chars() {
        if in_quotes {
            current.push(ch);
            if ch == quote_char {
                in_quotes = false;
            }
        } else if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
            current.push(ch);
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Normalizes CSS/Markdown length units to Typst units.
#[must_use]
pub fn normalize_typst_length(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(px_val) = trimmed.strip_suffix("px") {
        format!("{px_val}pt")
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("{trimmed}pt")
    } else {
        trimmed.to_owned()
    }
}

/// Parses a standalone Markdown image line `![alt](src){attrs}` returning `(alt, src, attrs)`.
#[must_use]
pub fn parse_markdown_figure_image_line(trimmed: &str) -> Option<(String, String, FigureAttrs)> {
    if !trimmed.starts_with("![") {
        return None;
    }
    let close_alt = trimmed.find("](")?;
    let alt = trimmed[2..close_alt].trim().to_owned();
    let rest = &trimmed[close_alt + 2..];
    let close_url = rest.find(')')?;
    let raw_target = rest[..close_url].trim();
    let src = strip_target_title(raw_target).to_owned();
    let after = rest[close_url + 1..].trim();
    if !(after.is_empty() || (after.starts_with('{') && after.ends_with('}'))) {
        return None;
    }
    let attrs = if after.is_empty() {
        FigureAttrs::default()
    } else {
        parse_figure_attrs(after)
    };
    Some((alt, src, attrs))
}

fn strip_target_title(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('<')
        && let Some(end) = inner.find('>')
    {
        return inner[..end].trim();
    }
    if let Some(ws_idx) = trimmed.find(char::is_whitespace) {
        let after = trimmed[ws_idx..].trim_start();
        if after.starts_with('"') || after.starts_with('\'') || after.starts_with('(') {
            return &trimmed[..ws_idx];
        }
    }
    trimmed
}

/// Parses a Markdown table caption line `: Table title {#tbl:id note="..."}`.
#[must_use]
pub fn parse_table_caption_line(trimmed: &str) -> Option<(String, FigureAttrs)> {
    let rest = trimmed.strip_prefix(": ")?.trim();
    if rest.is_empty() {
        return None;
    }
    if let Some(brace_start) = rest.rfind('{')
        && rest.ends_with('}')
    {
        let caption = rest[..brace_start].trim().to_owned();
        let attrs = parse_figure_attrs(&rest[brace_start..]);
        return Some((caption, attrs));
    }
    Some((rest.to_owned(), FigureAttrs::default()))
}

/// Emits a Typst image or `#figure(image(...), caption: [...]) <label>` with optional note.
pub fn emit_typst_figure_image(
    out: &mut String,
    alt: &str,
    src: &str,
    attrs: &FigureAttrs,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
    escape_inline: impl Fn(&str) -> String,
) {
    let effective_caption = attrs
        .caption
        .as_deref()
        .filter(|c| !c.is_empty())
        .or_else(|| (!alt.is_empty()).then_some(alt));

    if effective_caption.is_some() || attrs.label.is_some() || attrs.note.is_some() {
        let image_expr =
            build_image_call(src, attrs.width.as_deref(), doc_dir, resolver, &escape_inline, true);
        if !out.is_empty() && !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str("#figure(\n  ");
        out.push_str(&image_expr);
        if let Some(cap) = effective_caption {
            let _ = write!(out, ",\n  caption: [{}]", escape_inline(cap));
        }
        out.push_str("\n)");
        if let Some(label) = attrs.label.as_deref() {
            let _ = write!(out, " <{label}>");
        }
        out.push_str("\n\n");
        emit_figure_note(out, attrs.note.as_deref(), &escape_inline);
    } else {
        let image_call =
            build_image_call(src, attrs.width.as_deref(), doc_dir, resolver, &escape_inline, true);
        if !out.is_empty() && !out.ends_with("\n\n") {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push('\n');
        }
        let _ = writeln!(out, "{image_call}\n");
    }
}

/// Emits a Typst `#figure(grid(...), caption: [...]) <label>` for subfigures sharing one number.
pub fn emit_typst_subfigures(
    out: &mut String,
    items: &[(String, String, FigureAttrs)],
    container_attrs: &FigureAttrs,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
    escape_inline: impl Fn(&str) -> String,
) {
    if items.is_empty() {
        return;
    }
    let cols = items.len().clamp(1, 3);
    if !out.is_empty() && !out.ends_with("\n\n") {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str("#figure(\n  grid(\n");
    let _ = writeln!(out, "    columns: {cols},");
    out.push_str("    gutter: 12pt,\n");
    for (alt, src, attrs) in items {
        let img = build_image_call(src, attrs.width.as_deref(), doc_dir, resolver, &escape_inline, true);
        if alt.is_empty() {
            let _ = writeln!(out, "    [{img}],");
        } else {
            let _ = writeln!(
                out,
                "    [#block[{img} #v(3pt) #text(size: 0.85em)[{}]]],",
                escape_inline(alt)
            );
        }
    }
    out.push_str("  )");
    if let Some(cap) = container_attrs.caption.as_deref().filter(|c| !c.is_empty()) {
        let _ = write!(out, ",\n  caption: [{}]", escape_inline(cap));
    }
    out.push_str("\n)");
    if let Some(label) = container_attrs.label.as_deref() {
        let _ = write!(out, " <{label}>");
    }
    out.push('\n');
    emit_figure_note(out, container_attrs.note.as_deref(), &escape_inline);
}

/// Emits an optional note block below a figure or table; emits nothing when `note` is `None`.
pub fn emit_figure_note(
    out: &mut String,
    note: Option<&str>,
    escape_inline: &impl Fn(&str) -> String,
) {
    if let Some(n) = note.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = writeln!(
            out,
            "#block(above: 4pt)[#text(size: 0.85em, fill: luma(90))[{}]]",
            escape_inline(n)
        );
    }
}

fn build_image_call(
    src: &str,
    width: Option<&str>,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
    escape_inline: &impl Fn(&str) -> String,
    content_mode_hash: bool,
) -> String {
    let prefix = if content_mode_hash { "#" } else { "" };
    if src.starts_with("http://") || src.starts_with("https://") {
        let escaped = escape_inline(src);
        return if content_mode_hash {
            format!("#emph[({escaped})]")
        } else {
            format!("emph[({escaped})]")
        };
    }
    if let Some(path) = resolve_image_path(src, doc_dir, resolver) {
        let safe = path.replace('\\', "\\\\").replace('"', "\\\"");
        match width {
            Some(w) => format!("{prefix}image(\"{safe}\", width: {w})"),
            None => format!("{prefix}image(\"{safe}\")"),
        }
    } else {
        let escaped = escape_inline(src);
        if content_mode_hash {
            format!("#emph[Missing image: {escaped}]")
        } else {
            format!("emph[Missing image: {escaped}]")
        }
    }
}

/// Ensures standalone Markdown image lines (`![alt](src){attrs}`) outside fenced code blocks are
/// separated by blank lines so Pandoc treats them as block figures instead of inline `#box`es.
#[must_use]
pub fn isolate_standalone_image_lines(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = String::with_capacity(markdown.len() + 32);
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !in_fence {
            if let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
                let len = trimmed.chars().take_while(|&c| c == first).count();
                if len >= 3 {
                    in_fence = true;
                    fence_char = first;
                    fence_len = len;
                    out.push_str(line);
                    out.push('\n');
                    continue;
                }
            }
        } else {
            let count = trimmed.chars().take_while(|&c| c == fence_char).count();
            if count >= fence_len && trimmed[count..].trim().is_empty() {
                in_fence = false;
            }
            out.push_str(line);
            out.push('\n');
            continue;
        }

        if parse_markdown_figure_image_line(trimmed).is_some() {
            if idx > 0 && !lines[idx - 1].trim().is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(line);
            out.push('\n');
            if idx + 1 < lines.len() && !lines[idx + 1].trim().is_empty() {
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }

    out
}

/// Matches a Typst cross-reference `@fig:id`, `@tbl:id`, or `@eq:id` at the start of `input`.
#[must_use]
pub fn parse_typst_crossref(input: &str) -> Option<&str> {
    if !(input.starts_with("@fig:") || input.starts_with("@tbl:") || input.starts_with("@eq:")) {
        return None;
    }
    let bytes = input.as_bytes();
    let mut end = 5; // after `@fig:` / `@tbl:`
    while end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-' | b':'))
    {
        end += 1;
    }
    (end > 5).then_some(&input[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_figure_attrs_and_table_caption() {
        let (cap, attrs) =
            parse_table_caption_line(": Datos de CO2 {#tbl:datos note=\"Fuente propia.\"} ")
                .expect("caption");
        assert_eq!(cap, "Datos de CO2");
        assert_eq!(attrs.label.as_deref(), Some("tbl:datos"));
        assert_eq!(attrs.note.as_deref(), Some("Fuente propia."));
    }

    #[test]
    fn parses_typst_crossrefs() {
        assert_eq!(parse_typst_crossref("@fig:aulas muestra"), Some("@fig:aulas"));
        assert_eq!(parse_typst_crossref("@tbl:datos."), Some("@tbl:datos"));
        assert_eq!(parse_typst_crossref("@otro"), None);
    }

    #[test]
    fn separates_figure_from_preceding_text_paragraph() {
        let mut out = String::from("#strong[GitHub Commits]\n");
        emit_typst_figure_image(
            &mut out,
            "GitHub Commits - TB1",
            "assets/test.png",
            &FigureAttrs::default(),
            None,
            None,
            |s| s.to_owned(),
        );
        assert!(out.contains("#strong[GitHub Commits]\n\n#figure(\n  #image("));
    }
}
