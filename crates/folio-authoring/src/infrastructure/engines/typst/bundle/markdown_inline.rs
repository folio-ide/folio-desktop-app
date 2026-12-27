use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use folio_kernel::{WorkspaceFileResolver, parse_citation_key_at};
use super::equations::{EquationPlacement, render_typst_equation, try_parse_inline_math};
use super::figures::{normalize_typst_length, parse_typst_crossref};
use super::glossary::{GlossaryEntry, try_match_glossary_term};
use super::markdown::{emit_typst_image, extract_attr, strip_markdown_target_title};
use super::units::try_parse_inline_qty;

pub(super) fn format_inline_typst(input: &str) -> String {
    format_inline_typst_ctx(input, None, None)
}

pub(super) fn format_inline_typst_ctx(
    input: &str,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
) -> String {
    format_inline_with_footnotes(input, doc_dir, resolver, &HashMap::new())
}

pub(super) fn format_inline_with_footnotes(
    input: &str,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
    footnotes: &HashMap<String, String>,
) -> String {
    let empty_glossary = HashMap::new();
    format_inline_with_glossary(input, doc_dir, resolver, footnotes, &empty_glossary)
}

pub(super) fn format_inline_with_glossary(
    input: &str,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
    footnotes: &HashMap<String, String>,
    glossary: &HashMap<String, GlossaryEntry>,
) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if let Some((qty_typst, consumed)) = try_parse_inline_qty(&input[i..]) {
            out.push_str(&qty_typst);
            i += consumed;
            continue;
        }

        if bytes[i] == b'<'
            && let Some(consumed) =
                try_consume_inline_html(&input[i..], &mut out, doc_dir, resolver)
        {
            i += consumed;
            continue;
        }

        if bytes[i] == b'`'
            && let Some(end) = input[i + 1..].find('`')
        {
            let code = &input[i + 1..i + 1 + end];
            out.push('`');
            out.push_str(code);
            out.push('`');
            i += end + 2;
            continue;
        }

        if input[i..].starts_with("**")
            && let Some(end) = input[i + 2..].find("**")
        {
            let inner = &input[i + 2..i + 2 + end];
            if !inner.trim().is_empty() {
                let _ = write!(
                    out,
                    "#strong[{}]",
                    format_inline_typst_ctx(inner, doc_dir, resolver)
                );
            }
            i += end + 4;
            continue;
        }

        if bytes[i] == b'*'
            && let Some(end) = input[i + 1..].find('*')
        {
            let inner = &input[i + 1..i + 1 + end];
            if !inner.trim().is_empty() {
                let _ = write!(
                    out,
                    "#emph[{}]",
                    format_inline_typst_ctx(inner, doc_dir, resolver)
                );
            }
            i += end + 2;
            continue;
        }

        if bytes[i] == b'['
            && bytes.get(i + 1) == Some(&b'^')
            && let Some(close_bracket) = input[i + 2..].find(']')
            && bytes.get(i + 2 + close_bracket + 1) != Some(&b':')
        {
            let id = &input[i + 2..i + 2 + close_bracket];
            if !id.is_empty()
                && !id.contains(char::is_whitespace)
                && let Some(body) = footnotes.get(id)
            {
                let _ = write!(
                    out,
                    "#footnote[{}]",
                    format_inline_with_footnotes(body, doc_dir, resolver, footnotes)
                );
                i = i + 2 + close_bracket + 1;
                continue;
            }
        }

        if bytes[i] == b'['
            && let Some(close_bracket) = input[i + 1..].find("](")
            && let Some(close_paren) = input[i + 1 + close_bracket + 2..].find(')')
        {
            let label = &input[i + 1..i + 1 + close_bracket];
            let url_start = i + 1 + close_bracket + 2;
            let url = strip_markdown_target_title(&input[url_start..url_start + close_paren]);
            let safe_url = url.replace('\\', "\\\\").replace('"', "\\\"");
            let _ = write!(
                out,
                "#link(\"{safe_url}\")[{}]",
                format_inline_typst_ctx(label, doc_dir, resolver)
            );
            i = url_start + close_paren + 1;
            continue;
        }

        if bytes[i] == b'['
            && let Some((typst_cite, consumed)) = try_consume_bracketed_citation(&input[i..])
        {
            out.push_str(&typst_cite);
            i += consumed;
            continue;
        }

        if bytes[i] == b'@'
            && let Some(crossref) = parse_typst_crossref(&input[i..])
        {
            out.push_str(crossref);
            i += crossref.len();
            continue;
        }

        if bytes[i] == b'@'
            && (i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'_' | b'.' | b'\\')))
            && let Some(cite_key) = parse_citation_key_at(&input[i..])
        {
            let _ = write!(out, "#cite(<{cite_key}>, form: \"prose\")");
            i += 1 + cite_key.len();
            continue;
        }

        if bytes[i] == b'$'
            && let Some((inner, consumed)) = try_parse_inline_math(&input[i..])
        {
            out.push_str(&render_typst_equation(inner, EquationPlacement::Inline));
            i += consumed;
            continue;
        }

        let prev_byte = i.checked_sub(1).map(|idx| bytes[idx]);
        if let Some((gls_link, consumed)) = try_match_glossary_term(&input[i..], prev_byte, glossary)
        {
            out.push_str(&gls_link);
            i += consumed;
            continue;
        }

        let Some(ch) = input[i..].chars().next() else {
            break;
        };
        match ch {
            '#' | '$' | '@' | '<' | '>' | '\\' | '*' | '_' | '[' | ']' | '`' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
        i += ch.len_utf8();
    }

    out
}

fn try_consume_bracketed_citation(input: &str) -> Option<(String, usize)> {
    let rest = input.strip_prefix('[')?;
    let close = rest.find(']')?;
    if rest[..close].contains('\n') || rest[close + 1..].starts_with('(') {
        return None;
    }
    let inner = rest[..close].trim();
    if !inner.contains('@') {
        return None;
    }
    let parts: Vec<&str> = inner.split(';').map(str::trim).collect();
    let mut rendered = String::new();
    for part in parts {
        let key_start = part.find('@')?;
        let key = parse_citation_key_at(&part[key_start..])?;
        let after_key = part[key_start + 1 + key.len()..]
            .trim_start_matches([',', ' '])
            .trim();
        if after_key.is_empty() {
            let _ = write!(rendered, "#cite(<{key}>)");
        } else {
            let _ = write!(rendered, "#cite(<{key}>, supplement: [{after_key}])");
        }
    }
    Some((rendered, close + 2))
}

fn try_consume_inline_html(
    rest: &str,
    out: &mut String,
    doc_dir: Option<&Path>,
    resolver: Option<&dyn WorkspaceFileResolver>,
) -> Option<usize> {
    let close_gt = rest.find('>')?;
    let tag = &rest[..=close_gt];
    let lower = tag.to_ascii_lowercase();

    if lower == "<br>" || lower == "<br/>" || lower == "<br />" {
        out.push_str("#linebreak() ");
        return Some(close_gt + 1);
    }

    if lower.starts_with("<img ")
        && let Some(src) = extract_attr(tag, "src")
    {
        let width = extract_attr(tag, "width").map(|w| normalize_typst_length(&w));
        emit_typst_image(out, &src, width.as_deref(), doc_dir, resolver);
        return Some(close_gt + 1);
    }

    if (lower.starts_with("<div") && lower.contains("align=\"center\""))
        || (lower.starts_with("<p") && lower.contains("align=\"center\""))
        || lower == "<center>"
    {
        let close_tag = if lower.starts_with("<div") {
            "</div>"
        } else if lower.starts_with("<p") {
            "</p>"
        } else {
            "</center>"
        };
        if let Some(end_idx) = rest[close_gt + 1..].to_ascii_lowercase().find(close_tag) {
            let inner = &rest[close_gt + 1..close_gt + 1 + end_idx];
            let rendered = format_inline_typst_ctx(inner, doc_dir, resolver);
            let _ = write!(out, "#align(center)[{rendered}]");
            return Some(close_gt + 1 + end_idx + close_tag.len());
        }
        return Some(close_gt + 1);
    }

    let paired_tags = [
        ("<b>", "</b>", "#strong["),
        ("<strong>", "</strong>", "#strong["),
        ("<i>", "</i>", "#emph["),
        ("<em>", "</em>", "#emph["),
        ("<u>", "</u>", "#underline["),
        ("<sup>", "</sup>", "#super["),
        ("<sub>", "</sub>", "#sub["),
    ];
    for (open, close, typst_prefix) in paired_tags {
        if lower == open
            && let Some(end_idx) = rest[close_gt + 1..].to_ascii_lowercase().find(close)
        {
            let inner = &rest[close_gt + 1..close_gt + 1 + end_idx];
            let rendered = format_inline_typst_ctx(inner, doc_dir, resolver);
            let _ = write!(out, "{typst_prefix}{rendered}]");
            return Some(close_gt + 1 + end_idx + close.len());
        }
    }

    if lower == "<code>"
        && let Some(end_idx) = rest[close_gt + 1..].to_ascii_lowercase().find("</code>")
    {
        let inner = &rest[close_gt + 1..close_gt + 1 + end_idx];
        out.push('`');
        out.push_str(inner);
        out.push('`');
        return Some(close_gt + 1 + end_idx + "</code>".len());
    }

    if lower.starts_with("<a ")
        && let Some(href) = extract_attr(tag, "href")
        && let Some(end_idx) = rest[close_gt + 1..].to_ascii_lowercase().find("</a>")
    {
        let inner = &rest[close_gt + 1..close_gt + 1 + end_idx];
        let safe_url = href.replace('\\', "\\\\").replace('"', "\\\"");
        let rendered = format_inline_typst_ctx(inner, doc_dir, resolver);
        let _ = write!(out, "#link(\"{safe_url}\")[{rendered}]");
        return Some(close_gt + 1 + end_idx + "</a>".len());
    }

    if matches!(
        lower.as_str(),
        "<div>" | "</div>" | "<p>" | "</p>" | "<span>" | "</span>" | "</center>"
    ) {
        return Some(close_gt + 1);
    }

    None
}

pub(super) fn parse_footnote_def_line(trimmed: &str) -> Option<(&str, &str)> {
    let rest = trimmed.strip_prefix("[^")?;
    let close_idx = rest.find("]:")?;
    let id = &rest[..close_idx];
    if id.is_empty() || id.contains(char::is_whitespace) {
        return None;
    }
    let body = rest[close_idx + 2..].trim_start();
    Some((id, body))
}

pub(super) fn collect_footnote_definitions(lines: &[&str]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut idx = 0usize;
    while idx < lines.len() {
        let trimmed = lines[idx].trim();
        if let Some((id, body)) = parse_footnote_def_line(trimmed) {
            let mut full = body.to_owned();
            idx += 1;
            while idx < lines.len()
                && (lines[idx].starts_with("    ") || lines[idx].starts_with('\t'))
            {
                let cont = lines[idx].trim();
                if !cont.is_empty() {
                    if !full.is_empty() {
                        full.push(' ');
                    }
                    full.push_str(cont);
                }
                idx += 1;
            }
            map.insert(id.to_owned(), full);
            continue;
        }
        idx += 1;
    }
    map
}

#[cfg(test)]
mod tests {
    use crate::typst::markdown_to_typst;

    #[test]
    fn converts_markdown_footnotes_to_typst_footnotes() {
        let md = "El CO2 es un indicador[^1].\n\n[^1]: Medido en **ppm**.\n";
        let typst = markdown_to_typst(md, None);
        assert!(typst.contains("#footnote[Medido en #strong[ppm].]"));
        assert!(!typst.contains("[^1]:"));
    }
}
