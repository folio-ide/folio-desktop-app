use std::path::PathBuf;
use std::sync::Arc;
use super::{compose_bundle_items_checked, BundleInputFile, BundleItem, PdfBundleConfig};
use super::super::super::pdf_rasterizer::{
    PdfOutlineItem, PdfPageTextLayer, TempPdfFile, extract_pdf_outline,
    extract_pdf_page_text_layer, inspect_pdf_page_count, rasterize_pdf_page_png,
};
use folio_kernel::{
    CoreError, Diagnostic, DiagnosticCode, DiagnosticSource, DocumentEngine, DocumentFormat,
    DocumentId, DocumentSnapshot, ExportFormat, Severity, SourceSpan, WorkspaceFileResolver,
};
use folio_settings::i18n::LocalizedMessage;

/// Compiled Typst PDF retained on disk for lazy on-demand single-page rasterization.
#[derive(Debug)]
pub struct CompiledPdfDocument {
    pdf_file: Option<Arc<TempPdfFile>>,
    pdf_bytes: Option<Arc<Vec<u8>>>,
    typst_bin: Option<PathBuf>,
    workspace_root: Option<PathBuf>,
    page_count: usize,
    /// Diagnostics emitted during compilation.
    pub diagnostics: Vec<Diagnostic>,
    /// Combined Typst source used for line-level error reporting.
    pub typst_source: String,
}

impl CompiledPdfDocument {
    /// Returns the total number of compiled pages.
    #[must_use]
    pub const fn page_count(&self) -> usize {
        self.page_count
    }

    /// Rasterizes a single page (`0`-indexed) at `dpi` as PNG bytes on demand.
    #[must_use]
    pub fn render_page_png(&self, page_index: usize, dpi: u16) -> Option<Vec<u8>> {
        if let Some(ref bytes) = self.pdf_bytes
            && let Some(png) = render_pdf_bytes_page_png(bytes, page_index, dpi)
        {
            return Some(png);
        }
        if let Some(ref typst_bin) = self.typst_bin {
            return render_typst_page_png(
                typst_bin,
                self.workspace_root.as_deref(),
                &self.typst_source,
                page_index,
                dpi,
            )
            .ok();
        }
        let pdf = self.pdf_file.as_ref()?;
        rasterize_pdf_page_png(pdf.path(), page_index, dpi).ok()
    }

    /// Extracts selectable word bounding boxes for a single page (`0`-indexed).
    #[must_use]
    pub fn extract_page_text_layer(&self, page_index: usize) -> Option<PdfPageTextLayer> {
        let pdf = self.pdf_file.as_ref()?;
        extract_pdf_page_text_layer(pdf.path(), page_index).ok()
    }

    /// Extracts the PDF's hierarchical bookmark/outline tree, if present.
    #[must_use]
    pub fn extract_outline(&self) -> Vec<PdfOutlineItem> {
        if let Some(ref bytes) = self.pdf_bytes {
            let outline = extract_pdf_bytes_outline(bytes);
            if !outline.is_empty() {
                return outline;
            }
        }
        let Some(pdf) = self.pdf_file.as_ref() else {
            return Vec::new();
        };
        extract_pdf_outline(pdf.path())
    }
}

/// Compiles a multi-file PDF bundle into a lazy [`CompiledPdfDocument`] for virtualized previews.
///
/// # Errors
///
/// Returns [`CoreError`] if Typst compilation fails.
pub fn compile_bundle_document(
    engine: &dyn DocumentEngine,
    files: &[BundleInputFile],
    config: &PdfBundleConfig,
    resolver: &dyn WorkspaceFileResolver,
) -> Result<CompiledPdfDocument, CoreError> {
    let items: Vec<BundleItem> = files.iter().cloned().map(BundleItem::File).collect();
    compile_bundle_items(engine, &items, config, resolver)
}

/// Compiles any [`DocumentSnapshot`] with any [`DocumentEngine`] into a lazy [`CompiledPdfDocument`].
///
/// # Errors
///
/// Returns [`CoreError`] if temporary PDF staging or page inspection fails.
pub fn compile_snapshot_to_pdf_document(
    engine: &dyn DocumentEngine,
    snapshot: &DocumentSnapshot,
    resolver: &dyn WorkspaceFileResolver,
) -> Result<CompiledPdfDocument, CoreError> {
    let source = snapshot.text().to_owned();
    match engine.export(snapshot, resolver, ExportFormat::Pdf) {
        Ok(pdf_bytes) => {
            let pdf_file = Arc::new(TempPdfFile::from_bytes(&pdf_bytes)?);
            let page_count = inspect_pdf_page_count(pdf_file.path())?;
            Ok(CompiledPdfDocument {
                pdf_file: Some(pdf_file),
                pdf_bytes: None,
                typst_bin: None,
                workspace_root: None,
                page_count,
                diagnostics: Vec::new(),
                typst_source: source,
            })
        }
        Err(export_err) => {
            let diagnostics = vec![Diagnostic::new(
                snapshot.id().clone(),
                SourceSpan::new(0, 0),
                Severity::Error,
                DiagnosticSource::Engine,
                DiagnosticCode::from_static("engine.export_error"),
                LocalizedMessage::new(export_err.to_string()),
            )];
            Ok(CompiledPdfDocument {
                pdf_file: None,
                pdf_bytes: None,
                typst_bin: None,
                workspace_root: None,
                page_count: 0,
                diagnostics,
                typst_source: source,
            })
        }
    }
}

/// Compiles an ordered list of [`BundleItem`]s (files and optional TOC) into a lazy [`CompiledPdfDocument`].
///
/// # Errors
///
/// Returns [`CoreError`] if Typst compilation fails.
pub fn compile_bundle_items(
    engine: &dyn DocumentEngine,
    items: &[BundleItem],
    config: &PdfBundleConfig,
    resolver: &dyn WorkspaceFileResolver,
) -> Result<CompiledPdfDocument, CoreError> {
    let typst_source = compose_bundle_items_checked(items, config, Some(resolver))?;
    let snapshot = DocumentSnapshot::new(
        DocumentId::new("__folio_pdf_bundle__"),
        PathBuf::from("__folio_pdf_bundle__.typ"),
        DocumentFormat::TYPST,
        0,
        typst_source.clone(),
    );
    if let Some(ref typst_bin) = config.typst_bin {
        if let Ok(pdf_bytes) = engine.export(&snapshot, resolver, ExportFormat::Pdf) {
            let arc_bytes = Arc::new(pdf_bytes);
            if let Ok(pdf) = hayro::hayro_syntax::Pdf::new(Arc::clone(&arc_bytes)) {
                let page_count = pdf.pages().len();
                return Ok(CompiledPdfDocument {
                    pdf_file: None,
                    pdf_bytes: Some(arc_bytes),
                    typst_bin: Some(typst_bin.clone()),
                    workspace_root: config.workspace_root.clone(),
                    page_count,
                    diagnostics: Vec::new(),
                    typst_source,
                });
            }
        }
        match engine.compile(&snapshot, resolver) {
            Ok(compiled) => {
                let page_count = compiled.pages().len();
                let diagnostics = compiled.diagnostics().to_vec();
                return Ok(CompiledPdfDocument {
                    pdf_file: None,
                    pdf_bytes: None,
                    typst_bin: Some(typst_bin.clone()),
                    workspace_root: config.workspace_root.clone(),
                    page_count,
                    diagnostics,
                    typst_source,
                });
            }
            Err(compile_err) => {
                let diagnostics = vec![Diagnostic::new(
                    snapshot.id().clone(),
                    SourceSpan::new(0, 0),
                    Severity::Error,
                    DiagnosticSource::Engine,
                    DiagnosticCode::from_static("engine.compile_error"),
                    LocalizedMessage::new(compile_err.to_string()),
                )];
                return Ok(CompiledPdfDocument {
                    pdf_file: None,
                    pdf_bytes: None,
                    typst_bin: Some(typst_bin.clone()),
                    workspace_root: config.workspace_root.clone(),
                    page_count: 0,
                    diagnostics,
                    typst_source,
                });
            }
        }
    }
    compile_snapshot_to_pdf_document(engine, &snapshot, resolver)
}

fn render_pdf_bytes_page_png(
    pdf_bytes: &Arc<Vec<u8>>,
    page_index: usize,
    dpi: u16,
) -> Option<Vec<u8>> {
    let pdf = hayro::hayro_syntax::Pdf::new(Arc::clone(pdf_bytes)).ok()?;
    let page = pdf.pages().get(page_index)?;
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
    let w = u32::from(pixmap.width());
    let h = u32::from(pixmap.height());
    if w == 0 || h == 0 {
        return None;
    }
    let mut png_buf = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_buf, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixmap.data_as_u8_slice()).ok()?;
    writer.finish().ok()?;
    Some(png_buf)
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
    page_map: &std::collections::HashMap<hayro::hayro_syntax::object::ObjectIdentifier, usize>,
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
    page_map: &std::collections::HashMap<hayro::hayro_syntax::object::ObjectIdentifier, usize>,
    visited: &mut std::collections::HashSet<hayro::hayro_syntax::object::ObjectIdentifier>,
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

fn extract_pdf_bytes_outline(pdf_bytes: &Arc<Vec<u8>>) -> Vec<PdfOutlineItem> {
    use hayro::hayro_syntax::object::{Dict, ObjectIdentifier};
    use std::collections::{HashMap, HashSet};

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

fn render_typst_page_png(
    typst_bin: &std::path::Path,
    workspace_root: Option<&std::path::Path>,
    source: &str,
    page_index: usize,
    dpi: u16,
) -> Result<Vec<u8>, CoreError> {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let page_num = page_index + 1;
    let out_dir = std::env::temp_dir().join(format!(
        "folio-typst-png-{}-{page_num}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&out_dir);
    let out_png = out_dir.join(format!("page-{page_num}.png"));
    let _ = std::fs::remove_file(&out_png);

    let mut cmd = Command::new(typst_bin);
    cmd.args([
        "compile",
        "--format",
        "png",
        "--ppi",
        &dpi.to_string(),
        "--pages",
        &page_num.to_string(),
    ]);
    if let Some(root) = workspace_root {
        cmd.arg("--root").arg(root);
        let project_fonts = root.join("assets").join("fonts");
        if project_fonts.is_dir() {
            cmd.arg("--font-path").arg(&project_fonts);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let folio_fonts = home.join(".folio").join("fonts");
        if folio_fonts.is_dir() {
            cmd.arg("--font-path").arg(&folio_fonts);
        }
    }
    cmd.arg("-")
        .arg(&out_png)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| CoreError::EngineFailure {
        engine: "typst".to_owned(),
        reason: format!("Failed to spawn typst for PNG preview: {err}"),
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(source.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|err| CoreError::EngineFailure {
            engine: "typst".to_owned(),
            reason: format!("Failed waiting for typst PNG preview: {err}"),
        })?;
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&out_dir);
        return Err(CoreError::EngineFailure {
            engine: "typst".to_owned(),
            reason: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    let bytes = std::fs::read(&out_png).map_err(|err| CoreError::EngineFailure {
        engine: "typst".to_owned(),
        reason: format!("Missing rendered PNG page: {err}"),
    });
    let _ = std::fs::remove_dir_all(&out_dir);
    bytes
}

