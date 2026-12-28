//! Recursive workspace asset and diagram discovery.

use std::path::{Path, PathBuf};

/// Metadata for an image asset discovered under `<workspace>/assets`.
#[derive(Debug, Clone)]
pub struct AssetCatalogItem {
    /// Absolute filesystem path to the asset.
    pub abs_path: PathBuf,
    /// Workspace-relative POSIX path (e.g. `assets/images/fig1.png`).
    pub rel_path: String,
    /// File name without parent directories.
    pub file_name: String,
    /// Uppercase format badge (e.g. `PNG`, `SVG`).
    pub format_badge: String,
    /// Whether the asset is a vector format (`svg`).
    pub is_vector: bool,
    /// Optional pixel dimensions `(width, height)`.
    pub dimensions: Option<(usize, usize)>,
    /// File size in bytes.
    pub size_bytes: u64,
}

/// Recursively scans `<root>/assets` (including all nested subdirectories) for images.
#[must_use]
pub fn scan_workspace_assets(root: &Path) -> Vec<AssetCatalogItem> {
    let assets_dir = root.join("assets");
    if !assets_dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    collect_assets_recursive(root, &assets_dir, &mut out);
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    out
}

fn collect_assets_recursive(root: &Path, dir: &Path, out: &mut Vec<AssetCatalogItem>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_assets_recursive(root, &path, out);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let ext_lc = ext.to_ascii_lowercase();
        let is_supported = matches!(
            ext_lc.as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "gif"
                | "svg"
                | "avif"
                | "tiff"
                | "tif"
                | "bmp"
                | "ico"
        );
        if !is_supported {
            continue;
        }
        let rel_path = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = path.file_name().map_or_else(
            || rel_path.clone(),
            |n| n.to_string_lossy().into_owned(),
        );
        let size_bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        let dimensions = imagesize::size(&path).ok().map(|d| (d.width, d.height));
        let format_badge = ext_lc.to_ascii_uppercase();
        let is_vector = ext_lc == "svg";

        out.push(AssetCatalogItem {
            abs_path: path,
            rel_path,
            file_name,
            format_badge,
            is_vector,
            dimensions,
            size_bytes,
        });
    }
}

/// Scans `<ws_root>/assets/diagrams/` for saved diagram files and returns `(dir_exists, sorted_paths)`.
#[must_use]
pub fn scan_diagrams_dir(ws_root: &Path) -> (bool, Vec<PathBuf>) {
    let dir = ws_root.join("assets").join("diagrams");
    if !dir.is_dir() {
        return (false, Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (true, Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| {
                        matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "svg" | "png" | "drawio" | "jpg" | "jpeg" | "webp"
                        )
                    })
        })
        .collect();
    files.sort();
    (true, files)
}

/// Computes line-level usage locations (`"doc:line"`) for each asset across workspace documents.
#[must_use]
pub fn compute_asset_usages(
    items: &[(String, String)],
    docs: &[(String, PathBuf, Option<String>)],
) -> std::collections::HashMap<String, Vec<String>> {
    let mut map: std::collections::HashMap<String, Vec<String>> = items
        .iter()
        .map(|(rel, _)| (rel.clone(), Vec::new()))
        .collect();
    let mut by_name: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();
    for (rel, fname) in items {
        by_name.entry(fname.as_str()).or_default().push(rel.as_str());
    }

    for (doc_rel, abs_path, buffered) in docs {
        let text = buffered
            .as_deref()
            .map(str::to_owned)
            .or_else(|| std::fs::read_to_string(abs_path).ok())
            .unwrap_or_default();
        for (line_idx, line) in text.lines().enumerate() {
            for (fname, rels) in &by_name {
                if line.contains(fname) {
                    for rel in rels {
                        if line.contains(rel) || *fname == *rel || line.contains(fname) {
                            map.entry((*rel).to_owned())
                                .or_default()
                                .push(format!("{doc_rel}:{}", line_idx + 1));
                        }
                    }
                }
            }
        }
    }
    map
}

/// Ensures `<ws_root>/assets/diagrams/` exists on disk.
pub fn ensure_diagrams_dir(ws_root: &Path) -> std::io::Result<PathBuf> {
    let dir = ws_root.join("assets").join("diagrams");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Writes rendered diagram bytes to `<ws_root>/assets/diagrams/<stem>.<ext>`, returning the relative path.
pub fn save_diagram_asset(
    ws_root: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> std::io::Result<String> {
    let rel_path = format!("assets/diagrams/{stem}.{ext}");
    let abs_path = ws_root.join(&rel_path);
    if let Some(parent) = abs_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&abs_path, bytes)?;
    Ok(rel_path)
}

/// Returns a collision-free destination path inside `dir` for `file_name`.
#[must_use]
pub fn unique_asset_dest_path(dir: &Path, file_name: &str) -> PathBuf {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut n = 2usize;
    loop {
        let cand_name = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let cand = dir.join(cand_name);
        if !cand.exists() {
            return cand;
        }
        n += 1;
    }
}

/// Copies an external image asset into `dest`, creating parent directories if needed.
pub fn import_asset_file(src: &Path, dest: &Path) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(src, dest)?;
    Ok(())
}

/// Removes an asset file from disk.
pub fn delete_asset_file(abs_path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(abs_path)
}

/// Reads a diagram file's bytes from disk.
pub fn read_diagram_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

/// Reads arbitrary file bytes from disk if accessible.
#[must_use]
pub fn read_file_bytes(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// Reads arbitrary UTF-8 file text from disk if accessible.
#[must_use]
pub fn read_file_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Removes a directory tree from disk if present.
pub fn remove_dir_tree(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
}

/// Ensures a directory exists on disk, creating parent directories if needed.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if directory creation fails.
pub fn ensure_dir_exists(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

/// Counts direct entries inside a directory (`0` if unreadable).
#[must_use]
pub fn count_dir_entries(path: &Path) -> usize {
    std::fs::read_dir(path).ok().map_or(0, Iterator::count)
}

/// Reads a workspace document's text from disk when not buffered in memory.
#[must_use]
pub fn read_workspace_doc_text(ws_root: &Path, rel_path: &Path) -> Option<String> {
    std::fs::read_to_string(ws_root.join(rel_path)).ok()
}

/// Writes a workspace document's text to disk, creating parent directories if needed.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if directory creation or writing fails.
pub fn write_workspace_doc_text(
    ws_root: &Path,
    rel_path: &Path,
    content: &str,
) -> std::io::Result<()> {
    let dest = ws_root.join(rel_path);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(dest, content)
}

/// Writes binary bytes to an arbitrary path, creating parent directories if needed.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if directory creation or writing fails.
pub fn write_file_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

/// Writes rendered diagram preview bytes to a temporary file and returns its path.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if writing the temporary file fails.
pub fn write_temp_diagram_preview(bytes: &[u8], ext: &str) -> std::io::Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let temp_path =
        std::env::temp_dir().join(format!("folio-diagram-{}-{stamp}.{ext}", std::process::id()));
    std::fs::write(&temp_path, bytes)?;
    Ok(temp_path)
}

/// Returns the byte length of a file on disk if accessible.
#[must_use]
pub fn file_size_bytes(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}
