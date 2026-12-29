//! Per-chart minidirectory storage (`assets/charts/<name>/`).
//!
//! Each saved chart stores its editable specification (`<name>.chart.json`) alongside
//! a single rendered image (`<name>.svg` or `<name>.png`) in the user-chosen format.

use std::path::{Path, PathBuf};

const IMAGE_EXTS: &[&str] = &["svg", "png"];

/// A saved chart minidirectory discovered under `assets/charts/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartBundleEntry {
    /// Display name (folder name).
    pub name: String,
    /// Relative path from workspace root to the minidirectory.
    pub dir_rel: PathBuf,
    /// Absolute path to `<name>.chart.json`, if present.
    pub spec_path: Option<PathBuf>,
    /// Absolute path to the rendered image (`.svg` or `.png`), if present.
    pub image_path: Option<PathBuf>,
    /// Relative path from workspace root to the primary rendered image (or spec JSON).
    pub primary_rel: PathBuf,
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Scans `assets/charts/` for saved chart minidirectories.
#[must_use]
pub fn scan_chart_bundles(ws_root: &Path) -> (bool, Vec<ChartBundleEntry>) {
    let dir = ws_root.join("assets").join("charts");
    if !dir.is_dir() {
        return (false, Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (true, Vec::new());
    };

    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let Ok(dir_rel) = path.strip_prefix(ws_root).map(Path::to_path_buf) else {
            continue;
        };
        let mut spec_path = None;
        let mut image_path = None;
        if let Ok(children) = std::fs::read_dir(&path) {
            let mut files: Vec<PathBuf> = children.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
            files.sort();
            for f in files {
                let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if spec_path.is_none() && fname.ends_with(".chart.json") {
                    spec_path = Some(f);
                } else if image_path.is_none() && is_image_ext(&f) {
                    image_path = Some(f);
                }
            }
        }
        let Some(primary_abs) = image_path.as_ref().or(spec_path.as_ref()) else {
            continue;
        };
        let Ok(primary_rel) = primary_abs.strip_prefix(ws_root).map(Path::to_path_buf) else {
            continue;
        };
        out.push(ChartBundleEntry {
            name,
            dir_rel,
            spec_path,
            image_path,
            primary_rel,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (true, out)
}

/// Saves a chart minidirectory under `assets/charts/<stem>/` containing `<stem>.chart.json`
/// and `<stem>.<image_ext>`, removing any stale image of a different format.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if directory creation or writing fails.
pub fn save_chart_bundle(
    ws_root: &Path,
    stem: &str,
    spec_json: &str,
    image_ext: &str,
    image_bytes: &[u8],
) -> std::io::Result<ChartBundleEntry> {
    let dir_rel = PathBuf::from("assets").join("charts").join(stem);
    let dir_abs = ws_root.join(&dir_rel);
    std::fs::create_dir_all(&dir_abs)?;

    let spec_name = format!("{stem}.chart.json");
    let img_name = format!("{stem}.{image_ext}");

    if let Ok(entries) = std::fs::read_dir(&dir_abs) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if is_image_ext(&p) && fname != img_name {
                let _ = std::fs::remove_file(&p);
            }
        }
    }

    let spec_path = dir_abs.join(&spec_name);
    let image_path = dir_abs.join(&img_name);
    std::fs::write(&spec_path, spec_json)?;
    std::fs::write(&image_path, image_bytes)?;

    let primary_rel = dir_rel.join(&img_name);
    Ok(ChartBundleEntry {
        name: stem.to_owned(),
        dir_rel,
        spec_path: Some(spec_path),
        image_path: Some(image_path),
        primary_rel,
    })
}

/// Deletes a chart minidirectory from disk.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if removal fails.
pub fn delete_chart_bundle(ws_root: &Path, entry: &ChartBundleEntry) -> std::io::Result<()> {
    let dir_abs = ws_root.join(&entry.dir_rel);
    if dir_abs.is_dir() {
        std::fs::remove_dir_all(dir_abs)?;
    }
    Ok(())
}
