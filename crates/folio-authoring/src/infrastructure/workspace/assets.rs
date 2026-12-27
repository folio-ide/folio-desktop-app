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
