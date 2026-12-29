//! Word (`.docx`) export via Pandoc with on-the-fly Mermaid/PlantUML/SVG rasterization
//! and per-diagram failure reporting.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use folio_kernel::CoreError;

use super::BundleItem;
use super::diagrams::{
    TextDiagramKind, collect_diagram_diagnostics, parse_diagram_attrs_and_body,
    render_text_diagram_svg,
};

/// Result of exporting a document bundle to Word (`.docx`).
#[derive(Debug, Clone)]
pub struct DocxExportReport {
    /// Human-readable descriptions of diagrams that could not be rendered/included.
    pub failed_diagrams: Vec<String>,
}

/// Collects human-readable diagram failure summaries for any bundle items containing
/// invalid Mermaid/PlantUML blocks (used to warn on PDF export as well).
#[must_use]
pub fn collect_bundle_diagram_failures(items: &[BundleItem]) -> Vec<String> {
    let mut failed = Vec::new();
    for item in items {
        if let BundleItem::File(file) = item {
            let doc_id = folio_kernel::DocumentId::from_path(&file.relative_path);
            for diag in collect_diagram_diagnostics(&doc_id, &file.content) {
                failed.push(format!(
                    "{}: {}",
                    file.relative_path.display(),
                    diag.message().key().as_str()
                ));
            }
        }
    }
    failed
}

fn svg_to_png_bytes(svg: &str) -> Result<Vec<u8>, String> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &opt)
        .map_err(|err| format!("Invalid SVG output: {err}"))?;
    let size = tree.size().to_int_size();
    let scale = 2.0_f32;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let width = ((size.width() as f32) * scale).round().max(1.0) as u32;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let height = ((size.height() as f32) * scale).round().max(1.0) as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "Failed to allocate PNG pixmap".to_owned())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|err| format!("Failed encoding PNG: {err}"))
}

fn rasterize_svg_file_to_temp(
    svg_path: &Path,
    temp_dir: &Path,
    seq: &mut usize,
) -> Result<PathBuf, String> {
    let svg = std::fs::read_to_string(svg_path)
        .map_err(|err| format!("Failed reading {}: {err}", svg_path.display()))?;
    let png = svg_to_png_bytes(&svg)?;
    *seq += 1;
    let dest = temp_dir.join(format!("diagram-asset-{seq}.png"));
    std::fs::write(&dest, png).map_err(|err| format!("Failed writing temp PNG: {err}"))?;
    Ok(dest)
}

fn rewrite_svg_images_for_docx(
    line: &str,
    ws_root: Option<&Path>,
    doc_dir: Option<&Path>,
    temp_dir: &Path,
    seq: &mut usize,
    file_label: &str,
    line_no: usize,
    failed: &mut Vec<String>,
) -> String {
    let Some(img_start) = line.find("![") else {
        return line.to_owned();
    };
    let Some(alt_end) = line[img_start + 2..].find("](") else {
        return line.to_owned();
    };
    let paren_start = img_start + 2 + alt_end + 2;
    let Some(paren_end) = line[paren_start..].find(')') else {
        return line.to_owned();
    };
    let target = line[paren_start..paren_start + paren_end].trim();
    if !target.to_ascii_lowercase().ends_with(".svg") {
        return line.to_owned();
    }
    let resolved = doc_dir
        .map(|d| d.join(target))
        .filter(|p| p.is_file())
        .or_else(|| ws_root.map(|r| r.join(target)).filter(|p| p.is_file()));
    let Some(svg_abs) = resolved else {
        failed.push(format!("{file_label} (line {line_no}): missing SVG '{target}'"));
        return line.to_owned();
    };
    match rasterize_svg_file_to_temp(&svg_abs, temp_dir, seq) {
        Ok(temp_png) => {
            let mut out = String::with_capacity(line.len() + 32);
            out.push_str(&line[..paren_start]);
            out.push_str(&temp_png.to_string_lossy());
            out.push_str(&line[paren_start + paren_end..]);
            out
        }
        Err(err) => {
            failed.push(format!("{file_label} (line {line_no}): {err}"));
            line.to_owned()
        }
    }
}

fn prepare_markdown_for_docx(
    file_rel: &Path,
    content: &str,
    ws_root: Option<&Path>,
    temp_dir: &Path,
    seq: &mut usize,
    failed: &mut Vec<String>,
) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut out = String::with_capacity(content.len() + 128);
    let file_label = file_rel.display().to_string();
    let doc_dir = ws_root.and_then(|r| r.join(file_rel).parent().map(Path::to_path_buf));
    let mut idx = 0usize;

    while idx < lines.len() {
        let trimmed = lines[idx].trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let info = rest.trim();
            let lang = info
                .split(|c: char| c.is_whitespace() || c == '{')
                .next()
                .unwrap_or("");
            if let Some(kind) = TextDiagramKind::from_lang(lang) {
                let start_line = idx + 1;
                let mut body = Vec::new();
                idx += 1;
                while idx < lines.len() && !lines[idx].trim_start().starts_with("```") {
                    body.push(lines[idx]);
                    idx += 1;
                }
                if idx < lines.len() {
                    idx += 1;
                }
                let (attrs, clean_body) = parse_diagram_attrs_and_body(info, &body.join("\n"));
                match render_text_diagram_svg(kind, &clean_body)
                    .and_then(|svg| svg_to_png_bytes(&svg))
                {
                    Ok(png_bytes) => {
                        *seq += 1;
                        let img_path = temp_dir.join(format!("diagram-{seq}.png"));
                        if let Err(err) = std::fs::write(&img_path, png_bytes) {
                            failed.push(format!("{file_label} (line {start_line}): {err}"));
                        } else {
                            let caption = attrs.caption.unwrap_or_default();
                            let mut attr_parts = Vec::new();
                            if let Some(lbl) = attrs.label {
                                attr_parts.push(format!("#{lbl}"));
                            }
                            if let Some(w) = attrs.width {
                                attr_parts.push(format!("width={w}"));
                            }
                            let attr_suffix = if attr_parts.is_empty() {
                                String::new()
                            } else {
                                format!("{{{}}}", attr_parts.join(" "))
                            };
                            let _ = writeln!(
                                out,
                                "\n![{caption}]({}){attr_suffix}\n",
                                img_path.display()
                            );
                        }
                    }
                    Err(err) => {
                        failed.push(format!("{file_label} (line {start_line}): {err}"));
                        let _ = writeln!(
                            out,
                            "\n> **[Diagram error ({file_label}:{start_line})]** {err}\n"
                        );
                    }
                }
                continue;
            }
        }
        let rewritten = rewrite_svg_images_for_docx(
            lines[idx],
            ws_root,
            doc_dir.as_deref(),
            temp_dir,
            seq,
            &file_label,
            idx + 1,
            failed,
        );
        out.push_str(&rewritten);
        out.push('\n');
        idx += 1;
    }
    out
}

/// Exports ordered bundle items to a Word (`.docx`) file using Pandoc, rasterizing
/// inline Mermaid/PlantUML blocks and referenced SVG diagrams to temporary PNGs.
///
/// # Errors
///
/// Returns [`CoreError`] if Pandoc fails or the output file cannot be created.
pub fn export_bundle_items_docx(
    pandoc_bin: &Path,
    items: &[BundleItem],
    ws_root: Option<&Path>,
    out_docx: &Path,
) -> Result<DocxExportReport, CoreError> {
    use std::process::{Command, Stdio};

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let temp_dir =
        std::env::temp_dir().join(format!("folio-docx-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).map_err(|err| CoreError::EngineFailure {
        engine: "pandoc".to_owned(),
        reason: format!("Failed creating temp docx dir: {err}"),
    })?;

    let mut combined_md = String::new();
    let mut failed_diagrams = Vec::new();
    let mut seq = 0usize;

    for (i, item) in items.iter().enumerate() {
        if let BundleItem::File(file) = item {
            if i > 0 {
                combined_md.push_str("\n\n---\n\n");
            }
            let prepared = prepare_markdown_for_docx(
                &file.relative_path,
                &file.content,
                ws_root,
                &temp_dir,
                &mut seq,
                &mut failed_diagrams,
            );
            combined_md.push_str(&prepared);
        }
    }

    let input_md = temp_dir.join("bundle.md");
    if let Err(err) = std::fs::write(&input_md, &combined_md) {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return Err(CoreError::EngineFailure {
            engine: "pandoc".to_owned(),
            reason: format!("Failed writing temp markdown: {err}"),
        });
    }

    let mut resource_paths = vec![temp_dir.to_string_lossy().into_owned()];
    if let Some(root) = ws_root {
        resource_paths.push(root.to_string_lossy().into_owned());
    }
    let sep = if cfg!(windows) { ";" } else { ":" };

    let mut cmd = Command::new(pandoc_bin);
    cmd.arg(&input_md)
        .args(["-f", "markdown", "-t", "docx", "-o"])
        .arg(out_docx)
        .arg("--resource-path")
        .arg(resource_paths.join(sep))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output();
    let _ = std::fs::remove_dir_all(&temp_dir);

    let output = output.map_err(|err| CoreError::EngineFailure {
        engine: "pandoc".to_owned(),
        reason: format!("Failed to invoke pandoc: {err}"),
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CoreError::EngineFailure {
            engine: "pandoc".to_owned(),
            reason: format!("Pandoc docx export failed: {}", stderr.trim()),
        });
    }

    Ok(DocxExportReport { failed_diagrams })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::engines::typst::bundle::BundleInputFile;

    #[test]
    fn prepares_docx_markdown_and_reports_failed_mermaid_without_aborting() {
        let temp = std::env::temp_dir().join(format!("folio-docx-unit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();

        let md = "# Doc\n\n```mermaid {caption=\"Ok\" width=\"70%\" #fig-ok}\nflowchart LR\n  A --> B\n```\n\n```mermaid\ninvalid ??? syntax\n```\n";
        let mut failed = Vec::new();
        let mut seq = 0;
        let out = prepare_markdown_for_docx(
            Path::new("01.md"),
            md,
            None,
            &temp,
            &mut seq,
            &mut failed,
        );
        assert!(out.contains("![Ok]("));
        assert!(out.contains("{#fig-ok width=70%}"));
        assert_eq!(failed.len(), 1);
        assert!(failed[0].contains("01.md (line 8)"));

        let items = vec![BundleItem::File(BundleInputFile {
            relative_path: PathBuf::from("01.md"),
            content: md.to_owned(),
            is_markdown: true,
        })];
        assert_eq!(collect_bundle_diagram_failures(&items).len(), 1);
        let _ = std::fs::remove_dir_all(&temp);
    }
}
