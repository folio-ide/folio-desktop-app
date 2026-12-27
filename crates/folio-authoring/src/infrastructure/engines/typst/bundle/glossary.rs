//! Offline glossary parsing, automatic in-text linking, and Typst definition rendering.

use std::collections::HashMap;
use std::fmt::Write as _;

/// A glossary entry `(term, slug, definition)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlossaryEntry {
    pub term: String,
    pub slug: String,
    pub definition: String,
}

/// Collects all `::: glossary` ... `:::` blocks in `lines` into a map of `lowercase(term) -> GlossaryEntry`.
#[must_use]
pub fn collect_glossary_entries(lines: &[&str]) -> HashMap<String, GlossaryEntry> {
    let mut map = HashMap::new();
    let mut idx = 0usize;
    while idx < lines.len() {
        if lines[idx].trim().eq_ignore_ascii_case("::: glossary") {
            idx += 1;
            while idx < lines.len() && lines[idx].trim() != ":::" {
                if let Some(entry) = parse_glossary_line(lines[idx].trim()) {
                    map.insert(entry.term.to_ascii_lowercase(), entry);
                }
                idx += 1;
            }
        }
        idx += 1;
    }
    map
}

/// Parses a glossary definition line (`- **Term**: Def` or `Term: Def`).
#[must_use]
pub fn parse_glossary_line(trimmed: &str) -> Option<GlossaryEntry> {
    let line = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .unwrap_or(trimmed)
        .trim();
    if line.is_empty() {
        return None;
    }
    let (raw_term, raw_def) = line.split_once(':')?;
    let term = raw_term.trim().trim_matches('*').trim().to_owned();
    let definition = raw_def.trim().to_owned();
    if term.is_empty() || definition.is_empty() {
        return None;
    }
    Some(GlossaryEntry {
        slug: slugify(&term),
        term,
        definition,
    })
}

fn slugify(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for ch in term.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

/// Renders a `::: glossary` block as a styled Typst definition list with `<gls:slug>` anchors.
pub fn emit_typst_glossary_block(
    out: &mut String,
    entries: &[GlossaryEntry],
    escape_inline: impl Fn(&str) -> String,
) {
    if entries.is_empty() {
        return;
    }
    out.push_str("#block(above: 0.6em, below: 0.8em)[\n");
    for entry in entries {
        let safe_term = escape_inline(&entry.term);
        let safe_def = escape_inline(&entry.definition);
        let _ = writeln!(
            out,
            "  #block(below: 0.45em)[#strong[{safe_term}] <gls:{}> — {safe_def}]",
            entry.slug
        );
    }
    out.push_str("]\n");
}

/// Attempts to match a glossary term at `input[0]` (on a word boundary) and returns
/// `Some((typst_link, consumed_bytes))`.
#[must_use]
pub fn try_match_glossary_term(
    input: &str,
    prev_byte: Option<u8>,
    glossary: &HashMap<String, GlossaryEntry>,
) -> Option<(String, usize)> {
    if glossary.is_empty() {
        return None;
    }
    if let Some(pb) = prev_byte
        && (pb.is_ascii_alphanumeric() || pb == b'_')
    {
        return None;
    }

    let lower = input.to_ascii_lowercase();
    let mut best: Option<(&GlossaryEntry, usize)> = None;
    for (term_lower, entry) in glossary {
        if lower.starts_with(term_lower) {
            let len = entry.term.len();
            let next_ok = input
                .as_bytes()
                .get(len)
                .is_none_or(|&b| !(b.is_ascii_alphanumeric() || b == b'_'));
            if next_ok && best.is_none_or(|(_, best_len)| len > best_len) {
                best = Some((entry, len));
            }
        }
    }

    let (entry, len) = best?;
    let matched_text = &input[..len];
    let link = format!("#link(<gls:{}>)[#underline(stroke: 0.5pt + luma(140))[{matched_text}]]", entry.slug);
    Some((link, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_glossary_and_links_terms_on_word_boundaries() {
        let lines = vec![
            "::: glossary",
            "- **Ventilación cruzada**: Flujo de aire entre aberturas opuestas.",
            ":::",
        ];
        let map = collect_glossary_entries(&lines);
        assert_eq!(map.len(), 1);
        let (linked, len) =
            try_match_glossary_term("Ventilación cruzada en aulas", None, &map).expect("match");
        assert_eq!(len, "Ventilación cruzada".len());
        assert!(linked.contains("#link(<gls:ventilacin-cruzada>)"));
    }
}
