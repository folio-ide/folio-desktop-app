//! `.folio/pdf.toml` manifest ordering, title extraction, and filesystem sync helpers.

use folio_settings::config::PdfProjectConfig;
use std::path::Path;

/// A document entry in the project's `.folio/pdf.toml` ordering list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectOrderFileItem {
    /// Workspace-relative POSIX path.
    pub rel_path: String,
    /// File name without parent directories.
    pub file_name: String,
    /// Parent folder label (`"root"` when at workspace root).
    pub folder: String,
    /// Extracted heading/title or humanized file stem.
    pub display_title: String,
    /// Whether this file is included in the compiled PDF bundle.
    pub included: bool,
}

/// Returns whether a workspace-relative path is an orderable content document.
#[must_use]
pub fn is_orderable_doc_path(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    if lower.starts_with(".folio/")
        || lower.starts_with("templates/")
        || lower.starts_with("typst/templates/")
        || lower.starts_with("assets/")
        || lower.starts_with("dist/")
        || lower.starts_with("outputs/")
        || lower.starts_with(".agents/")
    {
        return false;
    }
    Path::new(&lower)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext, "md" | "markdown" | "typ"))
}

/// Builds a [`ProjectOrderFileItem`] by reading the document's leading heading/title.
#[must_use]
pub fn build_order_item(root: &Path, rel: &str, included: bool) -> ProjectOrderFileItem {
    let p = Path::new(rel);
    let file_name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel)
        .to_owned();
    let folder = p
        .parent()
        .and_then(|d| d.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("root")
        .to_owned();
    let display_title = extract_doc_title(&root.join(rel), &file_name);
    ProjectOrderFileItem {
        rel_path: rel.to_owned(),
        file_name,
        folder,
        display_title,
        included,
    }
}

fn extract_doc_title(abs_path: &Path, fallback_name: &str) -> String {
    if let Ok(raw) = std::fs::read_to_string(abs_path) {
        for line in raw.lines().take(40) {
            let trimmed = line.trim();
            if let Some(h) = trimmed.strip_prefix("# ") {
                let clean = h.trim();
                if !clean.is_empty() {
                    return clean.to_owned();
                }
            }
            if let Some(h) = trimmed.strip_prefix("= ") {
                let clean = h.trim();
                if !clean.is_empty() {
                    return clean.to_owned();
                }
            }
            if let Some(rest) = trimmed.strip_prefix("title:") {
                let clean = rest.trim().trim_end_matches(',').trim_matches('"');
                if !clean.is_empty() {
                    return clean.to_owned();
                }
            }
        }
    }
    Path::new(fallback_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(fallback_name)
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '_')
        .replace(['-', '_'], " ")
}

/// Finds the first pair of sorted relative paths in the same folder sharing a leading numeric prefix.
#[must_use]
pub fn find_duplicate_numbered_pair(sorted_rel_paths: &[String]) -> Option<(String, String, String)> {
    let mut prev: Option<(&str, String, &str)> = None;
    for rel in sorted_rel_paths {
        let p = Path::new(rel);
        let folder = p.parent().and_then(|d| d.to_str()).unwrap_or("");
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or(rel);
        let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        if let Some((pf, ref pd, pn)) = prev
            && pf == folder
            && pd == &digits
        {
            return Some((digits, pn.to_owned(), name.to_owned()));
        }
        prev = Some((folder, digits, name));
    }
    None
}

fn part_priority(rel: &str) -> u8 {
    let norm = rel.replace('\\', "/");
    if norm.starts_with("front-matter/") {
        0
    } else if norm.starts_with("chapters/")
        || norm.starts_with("content/")
        || norm.starts_with("markdown/")
        || norm.starts_with("typst/")
        || !norm.contains('/')
    {
        1
    } else if norm.starts_with("back-matter/") {
        2
    } else if norm.starts_with("annexes/") {
        3
    } else {
        4
    }
}

/// Compares two workspace-relative document paths by style part order first, then alphabetically.
#[must_use]
pub fn compare_by_part_and_name(a: &str, b: &str) -> std::cmp::Ordering {
    part_priority(a)
        .cmp(&part_priority(b))
        .then_with(|| a.cmp(b))
}

/// Returns a human-readable summary of files whose order changed in `.folio/pdf.toml` relative to `HEAD`.
#[must_use]
pub fn describe_uncommitted_order_change(ws_root: &Path) -> Option<String> {
    let head_out = std::process::Command::new("git")
        .args(["show", "HEAD:.folio/pdf.toml"])
        .current_dir(ws_root)
        .output()
        .ok()?;
    if !head_out.status.success() {
        return None;
    }
    let head_raw = String::from_utf8(head_out.stdout).ok()?;
    let head_cfg: PdfProjectConfig = toml::from_str(&head_raw).ok()?;
    let cur_cfg = PdfProjectConfig::load_for_workspace(ws_root).ok()?;
    if head_cfg.files == cur_cfg.files {
        return None;
    }

    let moved: Vec<String> = cur_cfg
        .files
        .iter()
        .enumerate()
        .filter_map(|(cur_idx, path)| {
            let old_idx = head_cfg.files.iter().position(|p| p == path);
            if old_idx == Some(cur_idx) {
                None
            } else {
                Some(
                    Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path)
                        .to_owned(),
                )
            }
        })
        .take(4)
        .collect();

    if moved.is_empty() {
        Some(String::new())
    } else {
        Some(moved.join(", "))
    }
}

/// Inserts a newly created document into `.folio/pdf.toml` if the manifest already tracks files.
/// Returns `Some((file_name, folder_label))` when inserted into a manually ordered folder.
#[must_use]
pub fn sync_manifest_on_create(ws_root: &Path, rel_str: &str) -> Option<(String, String)> {
    if !is_orderable_doc_path(rel_str) {
        return None;
    }
    let mut cfg = PdfProjectConfig::load_for_workspace(ws_root).unwrap_or_default();
    if cfg.files.is_empty() || cfg.files.iter().any(|f| f == rel_str) {
        return None;
    }
    let p = Path::new(rel_str);
    let folder = p
        .parent()
        .and_then(|d| d.to_str())
        .unwrap_or("")
        .to_owned();
    let file_name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel_str)
        .to_owned();

    let is_manual = cfg.files.windows(2).any(|w| {
        let f0 = Path::new(&w[0]).parent().and_then(|d| d.to_str()).unwrap_or("");
        let f1 = Path::new(&w[1]).parent().and_then(|d| d.to_str()).unwrap_or("");
        f0 == f1 && w[0] > w[1]
    });

    let folder_indices: Vec<usize> = cfg
        .files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let f_dir = Path::new(f).parent().and_then(|d| d.to_str()).unwrap_or("");
            (f_dir == folder).then_some(i)
        })
        .collect();

    let insert_idx = if is_manual {
        folder_indices
            .last()
            .map_or(cfg.files.len(), |&last| last + 1)
    } else if folder_indices.is_empty() {
        cfg.files.len()
    } else {
        folder_indices
            .iter()
            .copied()
            .find(|&i| cfg.files[i].as_str() > rel_str)
            .unwrap_or_else(|| folder_indices[folder_indices.len() - 1] + 1)
    };

    cfg.files.insert(insert_idx, rel_str.to_owned());
    let _ = cfg.save_for_workspace(ws_root);

    if is_manual {
        let folder_label = if folder.is_empty() {
            "root".to_owned()
        } else {
            folder
        };
        Some((file_name, folder_label))
    } else {
        None
    }
}

/// Updates `.folio/pdf.toml` file paths after a rename or move in the workspace.
pub fn sync_manifest_on_rename(ws_root: &Path, from_rel: &Path, to_rel: &Path, is_dir: bool) {
    let Ok(mut cfg) = PdfProjectConfig::load_for_workspace(ws_root) else {
        return;
    };
    if cfg.files.is_empty() {
        return;
    }
    let from_str = from_rel.to_string_lossy().replace('\\', "/");
    let to_str = to_rel.to_string_lossy().replace('\\', "/");
    let mut changed = false;
    for entry in &mut cfg.files {
        if is_dir {
            let prefix = format!("{from_str}/");
            if let Some(rest) = entry.strip_prefix(&prefix) {
                *entry = format!("{to_str}/{rest}");
                changed = true;
            }
        } else if *entry == from_str {
            entry.clone_from(&to_str);
            changed = true;
        }
    }
    if changed {
        let _ = cfg.save_for_workspace(ws_root);
    }
}

/// Removes deleted file or directory entries from `.folio/pdf.toml`.
pub fn sync_manifest_on_delete(ws_root: &Path, target: &Path, is_dir: bool) {
    let Ok(mut cfg) = PdfProjectConfig::load_for_workspace(ws_root) else {
        return;
    };
    if cfg.files.is_empty() {
        return;
    }
    let target_str = target.to_string_lossy().replace('\\', "/");
    let prev_len = cfg.files.len();
    if is_dir {
        let prefix = format!("{target_str}/");
        cfg.files.retain(|f| !f.starts_with(&prefix));
    } else {
        cfg.files.retain(|f| f != &target_str);
    }
    if cfg.files.len() != prev_len {
        let _ = cfg.save_for_workspace(ws_root);
    }
}
