//! Native in-process PDF metadata, outline, and single-page PNG rasterization via `hayro`.
//!
//! Keeps memory bounded to only the visible viewport pages, even for large documents,
//! without requiring external Poppler (`pdfinfo`, `pdftoppm`, `pdftohtml`) binaries.

use folio_kernel::CoreError;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static PDF_SEQ: AtomicU64 = AtomicU64::new(1);

/// RAII handle to a temporary compiled PDF file on disk.
#[derive(Debug)]
pub struct TempPdfFile {
    path: PathBuf,
}

impl TempPdfFile {
    /// Writes `bytes` into a unique temporary `.pdf` file cleaned up on drop.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::EngineFailure`] if writing the temporary file fails.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CoreError> {
        let seq = PDF_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "folio-pdf-studio-{}-{seq}.pdf",
            std::process::id()
        ));
        fs::write(&path, bytes).map_err(|err| CoreError::EngineFailure {
            engine: "pdf".to_owned(),
            reason: format!("Failed to stage temporary PDF: {err}"),
        })?;
        Ok(Self { path })
    }

    /// Returns the filesystem path to the temporary PDF.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempPdfFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Lightweight PDF document metadata extracted without rasterizing pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfMetadata {
    /// Total number of pages in the PDF.
    pub page_count: usize,
    /// Page width in typographic points (`72pt = 1in`).
    pub width_pt: f32,
    /// Page height in typographic points (`72pt = 1in`).
    pub height_pt: f32,
}

fn read_pdf_bytes(pdf_path: &Path) -> Result<Arc<Vec<u8>>, CoreError> {
    fs::read(pdf_path)
        .map(Arc::new)
        .map_err(|err| CoreError::EngineFailure {
            engine: "pdf".to_owned(),
            reason: format!("Failed to read PDF file '{}': {err}", pdf_path.display()),
        })
}

fn parse_pdf(pdf_bytes: &Arc<Vec<u8>>) -> Result<hayro::hayro_syntax::Pdf, CoreError> {
    hayro::hayro_syntax::Pdf::new(Arc::clone(pdf_bytes)).map_err(|err| CoreError::EngineFailure {
        engine: "pdf".to_owned(),
        reason: format!("Failed to parse PDF document: {err:?}"),
    })
}

/// Returns page count and page dimensions from in-memory PDF bytes without rasterizing any pages.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if `pdf_bytes` cannot be parsed as a valid PDF.
pub fn inspect_pdf_bytes_metadata(pdf_bytes: &Arc<Vec<u8>>) -> Result<PdfMetadata, CoreError> {
    let pdf = parse_pdf(pdf_bytes)?;
    let pages = pdf.pages();
    let page_count = pages.len();
    let (width_pt, height_pt) = pages
        .first()
        .map(hayro::hayro_syntax::page::Page::render_dimensions)
        .filter(|&(w, h)| w > 1.0 && h > 1.0)
        .unwrap_or((595.28, 841.89));
    Ok(PdfMetadata {
        page_count,
        width_pt,
        height_pt,
    })
}

/// Returns page count and page dimensions of `pdf_path` without rasterizing any pages.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if the file cannot be read or parsed as a valid PDF.
pub fn inspect_pdf_metadata(pdf_path: &Path) -> Result<PdfMetadata, CoreError> {
    let bytes = read_pdf_bytes(pdf_path)?;
    inspect_pdf_bytes_metadata(&bytes)
}

/// Returns the total page count of `pdf_path` without rasterizing any pages.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if the file cannot be read or parsed as a valid PDF.
pub fn inspect_pdf_page_count(pdf_path: &Path) -> Result<usize, CoreError> {
    Ok(inspect_pdf_metadata(pdf_path)?.page_count)
}

/// Rasterizes a single `0`-indexed page from in-memory PDF bytes at `dpi` into PNG bytes.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if parsing, rendering, or PNG encoding fails.
pub fn rasterize_pdf_bytes_page_png(
    pdf_bytes: &Arc<Vec<u8>>,
    page_index_0: usize,
    dpi: u16,
) -> Result<Vec<u8>, CoreError> {
    let pdf = parse_pdf(pdf_bytes)?;
    let page = pdf
        .pages()
        .get(page_index_0)
        .ok_or_else(|| CoreError::EngineFailure {
            engine: "pdf".to_owned(),
            reason: format!("PDF page index {page_index_0} is out of bounds"),
        })?;
    let scale = f32::from(dpi.clamp(24, 300)) / 72.0;
    let cache = hayro::RenderCache::new();
    let pixmap = hayro::render(
        page,
        &cache,
        &hayro::hayro_interpret::InterpreterSettings::default(),
        &hayro::RenderSettings::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        },
    );
    let width = u32::from(pixmap.width());
    let height = u32::from(pixmap.height());
    if width == 0 || height == 0 {
        return Err(CoreError::EngineFailure {
            engine: "pdf".to_owned(),
            reason: format!("Rendered PDF page {page_index_0} is empty"),
        });
    }
    let mut png_buf = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_buf, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|err| CoreError::EngineFailure {
        engine: "pdf".to_owned(),
        reason: format!("Failed to encode PNG header: {err}"),
    })?;
    writer
        .write_image_data(pixmap.data_as_u8_slice())
        .map_err(|err| CoreError::EngineFailure {
            engine: "pdf".to_owned(),
            reason: format!("Failed to write PNG image data: {err}"),
        })?;
    writer.finish().map_err(|err| CoreError::EngineFailure {
        engine: "pdf".to_owned(),
        reason: format!("Failed to finalize PNG buffer: {err}"),
    })?;
    Ok(png_buf)
}

/// Rasterizes a single `0`-indexed page from `pdf_path` at `dpi` into PNG bytes.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if reading, parsing, rendering, or PNG encoding fails.
pub fn rasterize_pdf_page_png(
    pdf_path: &Path,
    page_index_0: usize,
    dpi: u16,
) -> Result<Vec<u8>, CoreError> {
    let bytes = read_pdf_bytes(pdf_path)?;
    rasterize_pdf_bytes_page_png(&bytes, page_index_0, dpi)
}

/// A single word bounding box extracted from a PDF page in typographic points (`72pt = 1in`).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfTextWord {
    /// Word text content.
    pub text: String,
    /// Left edge in typographic points.
    pub x_min: f32,
    /// Top edge in typographic points.
    pub y_min: f32,
    /// Right edge in typographic points.
    pub x_max: f32,
    /// Bottom edge in typographic points.
    pub y_max: f32,
    /// `0`-based line index on the page (used to preserve line breaks when copying).
    pub line_idx: usize,
}

/// Selectable text geometry for a single PDF page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPageTextLayer {
    /// Page width in typographic points.
    pub width_pt: f32,
    /// Page height in typographic points.
    pub height_pt: f32,
    /// Ordered words on the page.
    pub words: Vec<PdfTextWord>,
}

/// A single heading/bookmark entry from a PDF document's outline tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfOutlineItem {
    /// Display title of the heading/bookmark.
    pub title: String,
    /// `1`-based target page number.
    pub page_1: usize,
    /// `1`-based nesting depth (`1` = top-level chapter/heading).
    pub level: usize,
}

/// Extracts word bounding boxes for `page_index_0` via `pdftotext -bbox-layout` when available.
///
/// # Errors
///
/// Returns [`CoreError::EngineFailure`] if `pdftotext` is unavailable, fails, or returns invalid XML.
pub fn extract_pdf_page_text_layer(
    pdf_path: &Path,
    page_index_0: usize,
) -> Result<PdfPageTextLayer, CoreError> {
    let page_1 = page_index_0.saturating_add(1).to_string();
    let output = Command::new("pdftotext")
        .arg("-bbox-layout")
        .arg("-f")
        .arg(&page_1)
        .arg("-l")
        .arg(&page_1)
        .arg(pdf_path)
        .arg("-")
        .output()
        .map_err(|err| CoreError::EngineFailure {
            engine: "pdftotext".to_owned(),
            reason: format!("Failed to execute pdftotext: {err}"),
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(CoreError::EngineFailure {
            engine: "pdftotext".to_owned(),
            reason: if stderr.is_empty() {
                format!("pdftotext exited with {}", output.status)
            } else {
                stderr
            },
        });
    }
    let xml = String::from_utf8_lossy(&output.stdout);
    parse_pdftotext_bbox_xml(&xml).ok_or_else(|| CoreError::EngineFailure {
        engine: "pdftotext".to_owned(),
        reason: "Could not parse page text geometry from pdftotext output".to_owned(),
    })
}

/// Extracts the hierarchical PDF bookmark/outline tree from in-memory PDF bytes.
///
/// Returns an empty list if the PDF has no outline or cannot be parsed.
#[must_use]
pub fn extract_pdf_bytes_outline(pdf_bytes: &Arc<Vec<u8>>) -> Vec<PdfOutlineItem> {
    use hayro::hayro_syntax::object::{Dict, ObjectIdentifier};

    let Ok(pdf) = hayro::hayro_syntax::Pdf::new(Arc::clone(pdf_bytes)) else {
        return Vec::new();
    };
    let xref = pdf.xref();
    let mut page_map: HashMap<ObjectIdentifier, usize> = HashMap::new();
    for (idx, page) in pdf.pages().iter().enumerate() {
        if let Some(id) = page.raw().obj_id() {
            page_map.insert(id, idx + 1);
        }
    }

    let Some(catalog) = xref.get::<Dict<'_>>(xref.root_id()) else {
        return Vec::new();
    };
    let Some(outlines_root) = catalog.get::<Dict<'_>>(b"Outlines") else {
        return Vec::new();
    };

    let mut items = Vec::new();
    let mut visited = HashSet::new();
    walk_pdf_outline(
        outlines_root.get_ref(b"First"),
        1,
        xref,
        &page_map,
        &mut visited,
        &mut items,
    );
    items
}

/// Extracts the hierarchical PDF bookmark/outline tree from `pdf_path`.
///
/// Returns an empty list if the PDF has no outline or cannot be read.
#[must_use]
pub fn extract_pdf_outline(pdf_path: &Path) -> Vec<PdfOutlineItem> {
    let Ok(bytes) = read_pdf_bytes(pdf_path) else {
        return Vec::new();
    };
    extract_pdf_bytes_outline(&bytes)
}

fn decode_pdf_string(raw: &[u8]) -> String {
    if let Some(rest) = raw.strip_prefix(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    }
}

fn resolve_outline_dest_page(
    item: &hayro::hayro_syntax::object::Dict<'_>,
    page_map: &HashMap<hayro::hayro_syntax::object::ObjectIdentifier, usize>,
) -> Option<usize> {
    use hayro::hayro_syntax::object::{Array, Dict, MaybeRef};
    let arr = item.get::<Array<'_>>(b"Dest").or_else(|| {
        let action = item.get::<Dict<'_>>(b"A")?;
        action.get::<Array<'_>>(b"D")
    })?;
    let first_ref = arr.raw_iter().next().and_then(|obj| match obj {
        MaybeRef::Ref(r) => Some(r.into()),
        MaybeRef::NotRef(_) => None,
    })?;
    page_map.get(&first_ref).copied()
}

fn walk_pdf_outline(
    mut current_ref: Option<hayro::hayro_syntax::object::ObjRef>,
    level: usize,
    xref: &hayro::hayro_syntax::xref::XRef,
    page_map: &HashMap<hayro::hayro_syntax::object::ObjectIdentifier, usize>,
    visited: &mut HashSet<hayro::hayro_syntax::object::ObjectIdentifier>,
    out: &mut Vec<PdfOutlineItem>,
) {
    use hayro::hayro_syntax::object::{Dict, ObjectIdentifier, String as PdfString};
    if level > 6 {
        return;
    }
    while let Some(obj_ref) = current_ref {
        let id: ObjectIdentifier = obj_ref.into();
        if !visited.insert(id) {
            break;
        }
        let Some(dict) = xref.get::<Dict<'_>>(id) else {
            break;
        };
        let title = dict
            .get::<PdfString<'_>>(b"Title")
            .map(|s| decode_pdf_string(s.as_bytes()).trim().to_owned())
            .unwrap_or_default();
        if !title.is_empty()
            && let Some(page_1) = resolve_outline_dest_page(&dict, page_map)
        {
            out.push(PdfOutlineItem {
                title,
                page_1,
                level,
            });
        }
        walk_pdf_outline(
            dict.get_ref(b"First"),
            level + 1,
            xref,
            page_map,
            visited,
            out,
        );
        current_ref = dict.get_ref(b"Next");
    }
}

fn parse_pdftotext_bbox_xml(xml: &str) -> Option<PdfPageTextLayer> {
    let opts = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(xml, opts).ok()?;
    let page_node = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "page")?;
    let width_pt = page_node.attribute("width")?.parse::<f32>().ok()?;
    let height_pt = page_node.attribute("height")?.parse::<f32>().ok()?;
    let mut words = Vec::new();
    let mut line_idx = 0usize;
    for line_node in page_node
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "line")
    {
        let mut pushed_in_line = false;
        for word_node in line_node
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "word")
        {
            let text = word_node.text().unwrap_or("").trim();
            if text.is_empty() {
                continue;
            }
            let (Some(x_min), Some(y_min), Some(x_max), Some(y_max)) = (
                word_node.attribute("xMin").and_then(|v| v.parse::<f32>().ok()),
                word_node.attribute("yMin").and_then(|v| v.parse::<f32>().ok()),
                word_node.attribute("xMax").and_then(|v| v.parse::<f32>().ok()),
                word_node.attribute("yMax").and_then(|v| v.parse::<f32>().ok()),
            ) else {
                continue;
            };
            words.push(PdfTextWord {
                text: text.to_owned(),
                x_min,
                y_min,
                x_max,
                y_max,
                line_idx,
            });
            pushed_in_line = true;
        }
        if pushed_in_line {
            line_idx += 1;
        }
    }
    Some(PdfPageTextLayer {
        width_pt,
        height_pt,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        extract_pdf_bytes_outline, inspect_pdf_bytes_metadata, parse_pdftotext_bbox_xml,
        rasterize_pdf_bytes_page_png,
    };
    use std::sync::Arc;

    fn minimal_pdf_bytes() -> Arc<Vec<u8>> {
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        let o1 = pdf.len();
        pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        let o2 = pdf.len();
        pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        let o3 = pdf.len();
        pdf.extend_from_slice(
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>\nendobj\n",
        );
        let xref_pos = pdf.len();
        let entry = |off: usize| format!("{off:010} 00000 n \n");
        pdf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        pdf.extend_from_slice(entry(o1).as_bytes());
        pdf.extend_from_slice(entry(o2).as_bytes());
        pdf.extend_from_slice(entry(o3).as_bytes());
        pdf.extend_from_slice(
            format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n")
                .as_bytes(),
        );
        Arc::new(pdf)
    }

    #[test]
    fn inspects_and_rasterizes_minimal_pdf_without_poppler() {
        let bytes = minimal_pdf_bytes();
        let meta = inspect_pdf_bytes_metadata(&bytes);
        assert!(meta.is_ok(), "expected valid metadata, got {meta:?}");
        if let Ok(meta) = meta {
            assert_eq!(meta.page_count, 1);
            assert!((meta.width_pt - 200.0).abs() < 0.01);
            assert!((meta.height_pt - 300.0).abs() < 0.01);
        }

        let png = rasterize_pdf_bytes_page_png(&bytes, 0, 72);
        assert!(png.is_ok(), "expected valid png, got {png:?}");
        if let Ok(png) = png {
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        }

        assert!(extract_pdf_bytes_outline(&bytes).is_empty());
    }

    #[test]
    fn rejects_invalid_pdf_bytes() {
        let bad = Arc::new(b"not a pdf".to_vec());
        assert!(inspect_pdf_bytes_metadata(&bad).is_err());
        assert!(rasterize_pdf_bytes_page_png(&bad, 0, 72).is_err());
        assert!(extract_pdf_bytes_outline(&bad).is_empty());
    }

    #[test]
    fn parses_pdftotext_bbox_words_and_lines() {
        let xml = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd"><html xmlns="http://www.w3.org/1999/xhtml"><body><doc><page width="595.27" height="841.89"><flow><block><line><word xMin="70.0" yMin="67.0" xMax="120.0" yMax="84.0">Hello</word><word xMin="124.0" yMin="67.0" xMax="160.0" yMax="84.0">World</word></line><line><word xMin="70.0" yMin="90.0" xMax="110.0" yMax="105.0">Next</word></line></block></flow></page></doc></body></html>"#;
        let Some(layer) = parse_pdftotext_bbox_xml(xml) else {
            panic!("valid bbox xml");
        };
        assert!((layer.width_pt - 595.27).abs() < 0.01);
        assert_eq!(layer.words.len(), 3);
        assert_eq!(layer.words[0].text, "Hello");
        assert_eq!(layer.words[0].line_idx, 0);
        assert_eq!(layer.words[1].text, "World");
        assert_eq!(layer.words[1].line_idx, 0);
        assert_eq!(layer.words[2].text, "Next");
        assert_eq!(layer.words[2].line_idx, 1);
    }
}
