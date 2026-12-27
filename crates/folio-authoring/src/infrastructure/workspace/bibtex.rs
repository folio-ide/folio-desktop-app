//! Workspace BibTeX (`references.bib`) backup, restoration, and citation-usage indexing.

use super::Workspace;
use folio_kernel::{
    BibEntry, BibEntryMetadata, DocumentFormat, extract_bib_metadata, extract_citation_hits,
    parse_bibtex_entries, remove_bibtex_entry,
};
use std::collections::HashMap;
use std::path::Path;

/// A `references.bib` entry paired with extracted display metadata and workspace citation count.
#[derive(Debug, Clone)]
pub struct BibSourceRow {
    /// Parsed BibTeX entry.
    pub entry: BibEntry,
    /// Extracted title, author, venue, and year metadata.
    pub meta: BibEntryMetadata,
    /// Number of citations referencing this key across workspace documents.
    pub cite_count: usize,
}

/// Copies non-empty `references.bib` to `.folio/references.bib.bak`.
pub fn sync_bib_backup(ws_root: &Path) {
    let bib_path = ws_root.join("references.bib");
    if let Ok(content) = std::fs::read_to_string(&bib_path)
        && !content.trim().is_empty()
    {
        let folio_dir = ws_root.join(".folio");
        let _ = std::fs::create_dir_all(&folio_dir);
        let _ = std::fs::write(folio_dir.join("references.bib.bak"), content);
    }
}

/// Returns whether `.folio/references.bib.bak` exists in the workspace.
#[must_use]
pub fn has_bib_backup(ws_root: &Path) -> bool {
    ws_root.join(".folio/references.bib.bak").is_file()
}

/// Restores `references.bib` from `.folio/references.bib.bak`, returning `true` on success.
#[must_use]
pub fn restore_bib_backup(ws_root: &Path) -> bool {
    let bak_path = ws_root.join(".folio/references.bib.bak");
    if let Ok(content) = std::fs::read_to_string(&bak_path) {
        return std::fs::write(ws_root.join("references.bib"), content).is_ok();
    }
    false
}

/// Collects all `references.bib` entries sorted by descending citation count across the workspace.
#[must_use]
pub fn collect_bib_source_rows(ws: &Workspace) -> Vec<BibSourceRow> {
    sync_bib_backup(ws.root());
    let bib_raw = std::fs::read_to_string(ws.root().join("references.bib")).unwrap_or_default();
    let entries = parse_bibtex_entries(&bib_raw);
    let mut counts: HashMap<String, usize> = HashMap::new();

    for doc in ws.entries() {
        let is_md = doc.format() == &DocumentFormat::MARKDOWN;
        let text = ws
            .buffer(doc.id())
            .map(|b| b.text().to_owned())
            .or_else(|| std::fs::read_to_string(ws.root().join(doc.relative_path())).ok())
            .unwrap_or_default();
        for hit in extract_citation_hits(&text, is_md) {
            *counts.entry(hit.key).or_insert(0) += 1;
        }
    }

    let mut rows: Vec<BibSourceRow> = entries
        .into_iter()
        .map(|entry| {
            let meta = extract_bib_metadata(&entry);
            let cite_count = counts.get(&entry.key).copied().unwrap_or(0);
            BibSourceRow {
                entry,
                meta,
                cite_count,
            }
        })
        .collect();
    rows.sort_by(|a, b| b.cite_count.cmp(&a.cite_count));
    rows
}

/// Removes a BibTeX entry by key from `references.bib` while keeping `.folio/references.bib.bak` synced.
#[must_use]
pub fn delete_bib_entry_from_workspace(ws_root: &Path, key: &str) -> bool {
    let bib_path = ws_root.join("references.bib");
    if let Ok(raw) = std::fs::read_to_string(&bib_path) {
        sync_bib_backup(ws_root);
        let updated = remove_bibtex_entry(&raw, key);
        if std::fs::write(&bib_path, updated).is_ok() {
            sync_bib_backup(ws_root);
            return true;
        }
    }
    false
}

/// Creates an empty `references.bib` file in the workspace root.
pub fn create_empty_bib_file(ws_root: &Path) -> std::io::Result<()> {
    std::fs::write(ws_root.join("references.bib"), "")
}

/// Appends a BibTeX entry to `references.bib` and updates `.folio/references.bib.bak`.
pub fn append_bib_entry_to_workspace(ws_root: &Path, entry: BibEntry) -> std::io::Result<()> {
    let bib_path = ws_root.join("references.bib");
    let existing = std::fs::read_to_string(&bib_path).unwrap_or_default();
    let updated = folio_kernel::append_bibtex_entries(&existing, &[entry]);
    std::fs::write(&bib_path, updated)?;
    sync_bib_backup(ws_root);
    Ok(())
}
