//! Shared BibTeX parsing, merging, citation scanning, and fuzzy key suggestion.

use std::collections::{HashMap, HashSet};

/// A single BibTeX entry parsed from a `.bib` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibEntry {
    /// Entry type (e.g. `article`, `book`, `inproceedings`).
    pub kind: String,
    /// Citation key (e.g. `rios2022`).
    pub key: String,
    /// Raw BibTeX block text including `@type{key, ...}`.
    pub raw: String,
}

/// Result of comparing an external `.bib` file against the project's `references.bib`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibMergePlan {
    /// Total valid entries found in the imported `.bib` file.
    pub total_imported: usize,
    /// Total entries already present in `references.bib`.
    pub existing_count: usize,
    /// Entries from the imported file whose keys do not exist in `references.bib`.
    pub new_entries: Vec<BibEntry>,
    /// Pairs of `(existing_entry, imported_entry)` sharing the same citation key.
    pub duplicates: Vec<(BibEntry, BibEntry)>,
}

/// A citation `@key` occurrence found in a Markdown or Typst document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationHit {
    /// Citation key without leading `@`.
    pub key: String,
    /// Byte start offset of the `@key` token.
    pub start: usize,
    /// Byte end offset (exclusive) of the `@key` token.
    pub end: usize,
}

/// Parses all `@type{key, ...}` entries from BibTeX content.
#[must_use]
pub fn parse_bibtex_entries(content: &str) -> Vec<BibEntry> {
    let mut entries = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            let entry_start = i;
            let mut cursor = i + 1;
            while cursor < bytes.len() && bytes[cursor].is_ascii_alphabetic() {
                cursor += 1;
            }
            let kind = content[i + 1..cursor].trim().to_ascii_lowercase();
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            let open_delim = bytes.get(cursor).copied();
            if matches!(open_delim, Some(b'{' | b'('))
                && kind != "comment"
                && kind != "preamble"
                && kind != "string"
            {
                let close_delim = if open_delim == Some(b'{') { b'}' } else { b')' };
                let key_start = cursor + 1;
                let mut depth = 1usize;
                let mut p = key_start;
                let mut in_quotes = false;
                while p < bytes.len() && depth > 0 {
                    let b = bytes[p];
                    if b == b'"' && (p == 0 || bytes[p - 1] != b'\\') {
                        in_quotes = !in_quotes;
                    } else if !in_quotes {
                        if b == open_delim.unwrap() {
                            depth += 1;
                        } else if b == close_delim {
                            depth -= 1;
                            if depth == 0 {
                                p += 1;
                                break;
                            }
                        }
                    }
                    p += 1;
                }
                if depth == 0 {
                    let body = &content[key_start..p - 1];
                    if let Some(comma) = body.find(',') {
                        let key = body[..comma].trim();
                        if !key.is_empty() && !key.contains(char::is_whitespace) {
                            entries.push(BibEntry {
                                kind,
                                key: key.to_owned(),
                                raw: content[entry_start..p].trim().to_owned(),
                            });
                        }
                    }
                    i = p;
                    continue;
                }
            }
        }
        i += 1;
    }

    entries
}

/// Computes a merge plan between existing `references.bib` content and an imported `.bib` file.
#[must_use]
pub fn plan_bibtex_merge(existing_bib: &str, imported_bib: &str) -> BibMergePlan {
    let existing_entries = parse_bibtex_entries(existing_bib);
    let imported_entries = parse_bibtex_entries(imported_bib);
    let existing_by_key: HashMap<&str, &BibEntry> = existing_entries
        .iter()
        .map(|e| (e.key.as_str(), e))
        .collect();

    let mut new_entries = Vec::new();
    let mut duplicates = Vec::new();
    let mut seen_imported = HashSet::new();

    for entry in imported_entries {
        if !seen_imported.insert(entry.key.clone()) {
            continue;
        }
        if let Some(&existing) = existing_by_key.get(entry.key.as_str()) {
            duplicates.push((existing.clone(), entry));
        } else {
            new_entries.push(entry);
        }
    }

    BibMergePlan {
        total_imported: new_entries.len() + duplicates.len(),
        existing_count: existing_entries.len(),
        new_entries,
        duplicates,
    }
}

/// Appends new BibTeX entries to `existing_bib` without altering existing entries.
#[must_use]
pub fn append_bibtex_entries(existing_bib: &str, new_entries: &[BibEntry]) -> String {
    if new_entries.is_empty() {
        return existing_bib.to_owned();
    }
    let mut out = existing_bib.trim_end().to_owned();
    for entry in new_entries {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&entry.raw);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Scans citation keys `@key` in Markdown or Typst text, ignoring cross-references (`@fig:`,
/// `@tbl:`, `@eq:`), code spans, fenced blocks, and email-like tokens (`user@domain`).
#[must_use]
pub fn extract_citation_hits(text: &str, is_markdown: bool) -> Vec<CitationHit> {
    let mut hits = Vec::new();
    let mut offset = 0usize;
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;

    for raw_line in text.split_inclusive('\n') {
        let line_len = raw_line.len();
        let trimmed = raw_line.trim();

        if is_markdown {
            if !in_fence {
                if let Some(first) = trimmed.chars().next().filter(|&c| c == '`' || c == '~') {
                    let len = trimmed.chars().take_while(|&c| c == first).count();
                    if len >= 3 {
                        in_fence = true;
                        fence_char = first;
                        fence_len = len;
                        offset += line_len;
                        continue;
                    }
                }
            } else {
                let count = trimmed.chars().take_while(|&c| c == fence_char).count();
                if count >= fence_len && trimmed[count..].trim().is_empty() {
                    in_fence = false;
                }
                offset += line_len;
                continue;
            }
        }

        let bytes = raw_line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'`'
                && let Some(end) = raw_line[i + 1..].find('`')
            {
                i += end + 2;
                continue;
            }
            if bytes[i] == b'@' {
                let prev_ok = i == 0
                    || !(bytes[i - 1].is_ascii_alphanumeric()
                        || matches!(bytes[i - 1], b'_' | b'.' | b'\\'));
                if prev_ok && let Some(key) = parse_citation_key_at(&raw_line[i..]) {
                    let end = i + 1 + key.len();
                    hits.push(CitationHit {
                        key: key.to_owned(),
                        start: offset + i,
                        end: offset + end,
                    });
                    i = end;
                    continue;
                }
            }
            i += 1;
        }
        offset += line_len;
    }

    hits
}

/// Parses `@key` at the start of `input` if it is a bibliographic citation key (not `@fig:`,
/// `@tbl:`, `@eq:`, or `@preview/`).
#[must_use]
pub fn parse_citation_key_at(input: &str) -> Option<&str> {
    let rest = input.strip_prefix('@')?;
    if rest.starts_with("fig:")
        || rest.starts_with("tbl:")
        || rest.starts_with("eq:")
        || rest.starts_with("preview/")
    {
        return None;
    }
    let bytes = rest.as_bytes();
    let first = *bytes.first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut end = 1usize;
    while end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-' | b':'))
    {
        end += 1;
    }
    // Trim trailing ':' or '.' if punctuation
    while end > 1 && matches!(bytes[end - 1], b':' | b'.') {
        end -= 1;
    }
    Some(&rest[..end])
}

/// Finds the closest matching citation key in `candidates` using Levenshtein distance.
#[must_use]
pub fn suggest_similar_bib_key<'a>(missing: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let max_dist = (missing.len() / 2).clamp(2, 4);
    let mut best: Option<(&'a str, usize)> = None;
    let missing_lower = missing.to_ascii_lowercase();

    for &cand in candidates {
        let dist = levenshtein(&missing_lower, &cand.to_ascii_lowercase());
        if dist <= max_dist && best.is_none_or(|(_, best_d)| dist < best_d) {
            best = Some((cand, dist));
        }
    }
    best.map(|(k, _)| k)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];

    for (i, &ca) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

/// Extracted display metadata for a [`BibEntry`] (`title`, `author`, `venue`, `year`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BibEntryMetadata {
    /// Entry title (or key fallback).
    pub title: String,
    /// Author(s) or editor(s).
    pub author: String,
    /// Journal, booktitle, publisher, or institution.
    pub venue: String,
    /// Publication year.
    pub year: String,
}

/// Extracts `title`, `author`, `venue` (`journal`/`booktitle`/`publisher`), and `year` from a
/// [`BibEntry`].
#[must_use]
pub fn extract_bib_metadata(entry: &BibEntry) -> BibEntryMetadata {
    let title = extract_bib_field(&entry.raw, "title").unwrap_or_else(|| entry.key.clone());
    let author = extract_bib_field(&entry.raw, "author")
        .or_else(|| extract_bib_field(&entry.raw, "editor"))
        .unwrap_or_default();
    let venue = extract_bib_field(&entry.raw, "journal")
        .or_else(|| extract_bib_field(&entry.raw, "booktitle"))
        .or_else(|| extract_bib_field(&entry.raw, "publisher"))
        .or_else(|| extract_bib_field(&entry.raw, "institution"))
        .unwrap_or_default();
    let year = extract_bib_field(&entry.raw, "year").unwrap_or_default();
    BibEntryMetadata {
        title,
        author,
        venue,
        year,
    }
}

fn extract_bib_field(raw: &str, field: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel) = lower[cursor..].find(field) {
        let idx = cursor + rel;
        let prev_ok = idx == 0
            || !(raw.as_bytes()[idx - 1].is_ascii_alphanumeric() || raw.as_bytes()[idx - 1] == b'_');
        let after = idx + field.len();
        cursor = after;
        if !prev_ok {
            continue;
        }
        let rest = raw[after..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            continue;
        };
        let val_str = after_eq.trim_start();
        if let Some(inner) = val_str.strip_prefix('{') {
            let mut depth = 1usize;
            let mut end = 0usize;
            for (pos, ch) in inner.char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = pos;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if depth == 0 {
                return Some(clean_bib_value(&inner[..end]));
            }
        } else if let Some(inner) = val_str.strip_prefix('"') {
            if let Some(end) = inner.find('"') {
                return Some(clean_bib_value(&inner[..end]));
            }
        } else {
            let end = val_str
                .find([',', '\n', '}', ')'])
                .unwrap_or(val_str.len());
            let token = val_str[..end].trim();
            if !token.is_empty() {
                return Some(clean_bib_value(token));
            }
        }
    }
    None
}

fn clean_bib_value(raw: &str) -> String {
    raw.replace(['{', '}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Removes the BibTeX entry matching `key` from `content`.
#[must_use]
pub fn remove_bibtex_entry(content: &str, key: &str) -> String {
    let entries = parse_bibtex_entries(content);
    let kept: Vec<String> = entries
        .into_iter()
        .filter(|e| e.key != key)
        .map(|e| e.raw)
        .collect();
    if kept.is_empty() {
        String::new()
    } else {
        format!("{}\n", kept.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_merges_bibtex_preserving_existing() {
        let existing = "@article{rios2022,\n  author = {Ríos},\n  year = {2022}\n}\n";
        let imported = "@article{rios2022,\n  author = {Otro},\n  year = {2022}\n}\n@book{paredes2024,\n  author = {Paredes},\n  year = {2024}\n}\n";
        let plan = plan_bibtex_merge(existing, imported);
        assert_eq!(plan.total_imported, 2);
        assert_eq!(plan.existing_count, 1);
        assert_eq!(plan.duplicates.len(), 1);
        assert_eq!(plan.new_entries.len(), 1);
        assert_eq!(plan.new_entries[0].key, "paredes2024");

        let merged = append_bibtex_entries(existing, &plan.new_entries);
        assert!(merged.contains("Ríos"));
        assert!(!merged.contains("Otro"));
        assert!(merged.contains("paredes2024"));
    }

    #[test]
    fn suggests_closest_key() {
        let candidates = ["paredes2024", "rios2022", "smith2020"];
        assert_eq!(suggest_similar_bib_key("rios2023", &candidates), Some("rios2022"));
        assert_eq!(suggest_similar_bib_key("completelyunrelated", &candidates), None);
    }
}
