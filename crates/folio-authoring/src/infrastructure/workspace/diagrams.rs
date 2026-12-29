//! Per-diagram minidirectory storage (`assets/diagrams/<name>/`).
//!
//! Each diagram lives in its own folder containing its editable source code
//! (`.mmd`, `.puml`, `.drawio`, etc.) alongside a single rendered image in the
//! user-chosen format (`.svg` or `.png`).

use std::path::{Path, PathBuf};

const SOURCE_EXTS: &[&str] = &["mmd", "mermaid", "puml", "plantuml", "drawio"];
const IMAGE_EXTS: &[&str] = &["svg", "png", "jpg", "jpeg", "webp"];

/// A diagram entry discovered under `assets/diagrams/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramBundleEntry {
    /// Display name (folder name for minidirectories, or file stem for legacy flat files).
    pub name: String,
    /// Relative path from workspace root to the containing directory.
    pub dir_rel: PathBuf,
    /// Absolute path to the editable diagram source file, if present.
    pub source_path: Option<PathBuf>,
    /// Lowercase source file extension (e.g. `"mmd"`, `"puml"`, `"drawio"`).
    pub source_ext: Option<String>,
    /// Absolute path to the rendered image file, if present.
    pub image_path: Option<PathBuf>,
    /// Relative path from workspace root to the primary displayable file (image or `.drawio`).
    pub primary_rel: PathBuf,
    /// `true` when stored as a dedicated `assets/diagrams/<name>/` minidirectory.
    pub is_bundle_dir: bool,
}

fn is_ext_in(path: &Path, allowed: &[&str]) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    allowed.contains(&ext.as_str()).then_some(ext)
}

/// Scans `assets/diagrams/` for diagram minidirectories and legacy flat diagram files.
#[must_use]
pub fn scan_diagram_bundles(ws_root: &Path) -> (bool, Vec<DiagramBundleEntry>) {
    let dir = ws_root.join("assets").join("diagrams");
    if !dir.is_dir() {
        return (false, Vec::new());
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return (true, Vec::new());
    };

    let mut bundles = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(bundle) = scan_single_bundle_dir(ws_root, &path) {
                bundles.push(bundle);
            }
        } else if path.is_file() {
            if let Some(bundle) = scan_legacy_flat_file(ws_root, &path) {
                bundles.push(bundle);
            }
        }
    }

    bundles.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (true, bundles)
}

fn scan_single_bundle_dir(ws_root: &Path, dir: &Path) -> Option<DiagramBundleEntry> {
    let name = dir.file_name()?.to_str()?.to_owned();
    let dir_rel = dir.strip_prefix(ws_root).ok()?.to_path_buf();

    let mut source_path: Option<PathBuf> = None;
    let mut source_ext: Option<String> = None;
    let mut image_path: Option<PathBuf> = None;

    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    children.sort();

    for file in children {
        if source_path.is_none()
            && let Some(ext) = is_ext_in(&file, SOURCE_EXTS)
        {
            source_ext = Some(ext);
            source_path = Some(file);
            continue;
        }
        if image_path.is_none() && is_ext_in(&file, IMAGE_EXTS).is_some() {
            image_path = Some(file);
        }
    }

    let primary_abs = image_path.as_ref().or(source_path.as_ref())?;
    let primary_rel = primary_abs.strip_prefix(ws_root).ok()?.to_path_buf();

    Some(DiagramBundleEntry {
        name,
        dir_rel,
        source_path,
        source_ext,
        image_path,
        primary_rel,
        is_bundle_dir: true,
    })
}

fn scan_legacy_flat_file(ws_root: &Path, file: &Path) -> Option<DiagramBundleEntry> {
    let ext = file.extension()?.to_str()?.to_ascii_lowercase();
    let is_image = IMAGE_EXTS.contains(&ext.as_str());
    let is_drawio = ext == "drawio";
    if !is_image && !is_drawio {
        return None;
    }
    let name = file.file_stem()?.to_str()?.to_owned();
    let primary_rel = file.strip_prefix(ws_root).ok()?.to_path_buf();
    Some(DiagramBundleEntry {
        name,
        dir_rel: PathBuf::from("assets/diagrams"),
        source_path: is_drawio.then(|| file.to_path_buf()),
        source_ext: is_drawio.then_some(ext),
        image_path: is_image.then(|| file.to_path_buf()),
        primary_rel,
        is_bundle_dir: false,
    })
}

/// Saves a diagram minidirectory under `assets/diagrams/<stem>/` containing its source
/// code (`<stem>.<source_ext>`) and a single rendered image (`<stem>.<image_ext>`),
/// removing any stale rendered images of another format so only the user's chosen format remains.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if creating the minidirectory or writing files fails.
pub fn save_diagram_bundle(
    ws_root: &Path,
    stem: &str,
    source_ext: &str,
    source_text: &str,
    image_ext: &str,
    image_bytes: &[u8],
) -> std::io::Result<DiagramBundleEntry> {
    let dir_rel = PathBuf::from("assets").join("diagrams").join(stem);
    let dir_abs = ws_root.join(&dir_rel);
    std::fs::create_dir_all(&dir_abs)?;

    let src_name = format!("{stem}.{source_ext}");
    let img_name = format!("{stem}.{image_ext}");

    // Remove previous rendered images or other source files inside this minidirectory
    // so only the active source and single chosen image format remain.
    if let Ok(entries) = std::fs::read_dir(&dir_abs) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let is_other_img = is_ext_in(&p, IMAGE_EXTS).is_some() && fname != img_name;
            let is_other_src = is_ext_in(&p, SOURCE_EXTS).is_some() && fname != src_name;
            if is_other_img || is_other_src {
                let _ = std::fs::remove_file(&p);
            }
        }
    }

    let source_path = dir_abs.join(&src_name);
    let image_path = dir_abs.join(&img_name);
    std::fs::write(&source_path, source_text)?;
    std::fs::write(&image_path, image_bytes)?;

    let primary_rel = dir_rel.join(&img_name);
    Ok(DiagramBundleEntry {
        name: stem.to_owned(),
        dir_rel,
        source_path: Some(source_path),
        source_ext: Some(source_ext.to_owned()),
        image_path: Some(image_path),
        primary_rel,
        is_bundle_dir: true,
    })
}

/// Deletes a diagram minidirectory (or legacy flat file) from disk.
///
/// # Errors
///
/// Returns an [`std::io::Error`] if deletion fails.
pub fn delete_diagram_bundle(ws_root: &Path, entry: &DiagramBundleEntry) -> std::io::Result<()> {
    if entry.is_bundle_dir {
        let dir_abs = ws_root.join(&entry.dir_rel);
        if dir_abs.is_dir() {
            std::fs::remove_dir_all(dir_abs)?;
        }
    } else {
        let file_abs = ws_root.join(&entry.primary_rel);
        if file_abs.is_file() {
            std::fs::remove_file(file_abs)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_minidirectory_and_replaces_previous_image_format() {
        let root = std::env::temp_dir().join(format!("folio-diag-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let first = save_diagram_bundle(
            &root,
            "arch",
            "mmd",
            "flowchart LR\n  A --> B\n",
            "svg",
            b"<svg></svg>",
        )
        .unwrap();
        assert_eq!(first.primary_rel, PathBuf::from("assets/diagrams/arch/arch.svg"));
        assert!(root.join("assets/diagrams/arch/arch.mmd").is_file());
        assert!(root.join("assets/diagrams/arch/arch.svg").is_file());

        // Switching to PNG removes the old SVG so no duplicate images stay around.
        let second = save_diagram_bundle(
            &root,
            "arch",
            "mmd",
            "flowchart LR\n  A --> B\n",
            "png",
            b"PNG",
        )
        .unwrap();
        assert_eq!(second.primary_rel, PathBuf::from("assets/diagrams/arch/arch.png"));
        assert!(!root.join("assets/diagrams/arch/arch.svg").exists());
        assert!(root.join("assets/diagrams/arch/arch.png").is_file());

        let (exists, scanned) = scan_diagram_bundles(&root);
        assert!(exists);
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].name, "arch");
        assert_eq!(scanned[0].source_ext.as_deref(), Some("mmd"));

        delete_diagram_bundle(&root, &scanned[0]).unwrap();
        assert!(!root.join("assets/diagrams/arch").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
