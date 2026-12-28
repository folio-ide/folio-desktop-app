//! Generates first-page PNG thumbnails for project workspaces (PDF, Typst, or Markdown).

use std::path::{Path, PathBuf};

/// Renders the first page of a workspace's primary document as PNG bytes.
///
/// Checks `dist/*.pdf` first, then `typst/main.typ` or `main.typ`, and finally
/// `content/index.md` (or the first Markdown file in `content/`).
#[must_use]
pub fn render_project_thumbnail_png(typst_bin: &Path, ws_root: &Path) -> Option<Vec<u8>> {
    if let Some(pdf_path) = find_dist_pdf(ws_root)
        && let Some(bytes) = rasterize_pdf_first_page(&pdf_path)
    {
        return Some(bytes);
    }
    if let Some(entry) = resolve_project_typst_entry(ws_root)
        && let Some(bytes) = render_first_page_png(typst_bin, ws_root, &entry)
    {
        return Some(bytes);
    }
    if let Some(md_entry) = resolve_project_markdown_entry(ws_root) {
        return render_markdown_first_page_png(typst_bin, ws_root, &md_entry);
    }
    None
}

fn find_dist_pdf(ws_root: &Path) -> Option<PathBuf> {
    let dist = ws_root.join("dist");
    let entries = std::fs::read_dir(dist).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            return Some(p);
        }
    }
    None
}

fn rasterize_pdf_first_page(pdf_path: &Path) -> Option<Vec<u8>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let prefix = std::env::temp_dir().join(format!("folio-pdf-thumb-{stamp}"));
    let out_png = prefix.with_extension("png");
    let output = std::process::Command::new("pdftoppm")
        .arg("-png")
        .arg("-f")
        .arg("1")
        .arg("-l")
        .arg("1")
        .arg("-r")
        .arg("120")
        .arg("-singlefile")
        .arg(pdf_path)
        .arg(&prefix)
        .output()
        .ok()?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&out_png);
        return None;
    }
    let bytes = std::fs::read(&out_png).ok()?;
    let _ = std::fs::remove_file(&out_png);
    Some(bytes)
}

fn resolve_project_typst_entry(ws_root: &Path) -> Option<PathBuf> {
    for rel in ["typst/main.typ", "main.typ"] {
        let candidate = ws_root.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn resolve_project_markdown_entry(ws_root: &Path) -> Option<PathBuf> {
    let index = ws_root.join("content/index.md");
    if index.is_file() {
        return Some(index);
    }
    let content_dir = ws_root.join("content");
    let mut mds: Vec<PathBuf> = std::fs::read_dir(content_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        })
        .collect();
    mds.sort();
    mds.into_iter().next()
}

fn render_markdown_first_page_png(
    typst_bin: &Path,
    ws_root: &Path,
    md_path: &Path,
) -> Option<Vec<u8>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp_typ = std::env::temp_dir().join(format!("folio-md-thumb-{stamp}.typ"));
    let pandoc = std::process::Command::new("pandoc")
        .arg(md_path)
        .arg("--from=markdown")
        .arg("--to=typst")
        .arg("-o")
        .arg(&tmp_typ)
        .output()
        .ok()?;
    if !pandoc.status.success() {
        let _ = std::fs::remove_file(&tmp_typ);
        return None;
    }
    let bytes = render_first_page_png(typst_bin, ws_root, &tmp_typ);
    let _ = std::fs::remove_file(&tmp_typ);
    bytes
}

fn render_first_page_png(typst_bin: &Path, ws_root: &Path, entry: &Path) -> Option<Vec<u8>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let out_path = std::env::temp_dir().join(format!("folio-thumb-{stamp}.png"));
    let output = std::process::Command::new(typst_bin)
        .arg("compile")
        .arg("--root")
        .arg(ws_root)
        .arg("--pages")
        .arg("1")
        .arg("--format")
        .arg("png")
        .arg("--ppi")
        .arg("144")
        .arg(entry)
        .arg(&out_path)
        .output()
        .ok()?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&out_path);
        return None;
    }
    let bytes = std::fs::read(&out_path).ok()?;
    let _ = std::fs::remove_file(&out_path);
    Some(bytes)
}
