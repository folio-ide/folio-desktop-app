//! PDF Studio background compilation, page rasterization, presets, and PDF export.

use crate::shell::FolioShell;
use folio_authoring::typst::{
    HeadingStyle, MarginPreset, PaperSize, compile_bundle_items, compile_snapshot_to_pdf_document,
};
use folio_extensions::infrastructure::engine_registry::find_engine_for_extension;
use folio_kernel::{
    DocumentEngine, DocumentFormat, DocumentId, DocumentSnapshot, Severity,
};
use gpui_kit::gpui::{
    Context, Image, ImageFormat,
};
use std::sync::Arc;

mod export;
mod selection;

use super::super::build_typst_resolver;

impl FolioShell {
    fn resolve_pdf_studio_engine(&self) -> Result<(String, Arc<dyn DocumentEngine>, bool), String> {
        let pkg = find_engine_for_extension(&self.engines.catalog, "typ")
            .ok_or_else(|| "Typst engine is not registered in the engine catalog.".to_owned())?;
        if self.resolved_engine(&pkg.id).is_none() {
            return Err(
                "Typst engine is not installed. Install it in Settings → Engines.".to_owned(),
            );
        }
        let has_markdown = self.pdf_studio.entries.iter().any(|e| {
            e.included
                && !e.is_toc
                && e.relative_path
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        });
        if has_markdown && self.resolved_engine("pandoc").is_none() {
            return Err(
                "Pandoc is required to compile Markdown (.md) chapters to Typst. Install Pandoc in Settings → Engines."
                    .to_owned(),
            );
        }
        Ok((pkg.id.clone(), self.build_preview_engine(pkg), true))
    }

    fn primary_non_typst_snapshot(&self) -> Option<DocumentSnapshot> {
        let ws = self.workspace.as_ref()?;
        let rel = self
            .pdf_studio
            .entries
            .iter()
            .filter(|e| e.included && !e.is_toc)
            .find(|e| {
                e.relative_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n == "main.tex" || n == "index.md" || n == "main.md")
            })
            .or_else(|| self.pdf_studio.entries.iter().find(|e| e.included && !e.is_toc))?
            .relative_path
            .clone();
        let id = DocumentId::from_path(&rel);
        let text = ws
            .buffer(&id)
            .map(folio_authoring::workspace::DocumentBuffer::text)
            .or_else(|| folio_authoring::workspace::read_workspace_doc_text(ws.root(), &rel))?;
        let format = DocumentFormat::from_path(&rel);
        Some(DocumentSnapshot::new(id, rel, format, 0, text))
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn recompile_pdf_studio(&mut self, cx: &mut Context<Self>) {
        self.pdf_studio.has_unsaved_changes = !self.pdf_studio.style_overrides.is_empty()
            || self
                .pdf_studio
                .saved_config
                .as_ref()
                .is_some_and(|saved| saved != &self.pdf_studio.config);
        self.pdf_studio.generation += 1;
        let generation = self.pdf_studio.generation;

        let Some(ws) = &self.workspace else {
            return;
        };
        let (engine_id, engine, uses_typst_bundle) = match self.resolve_pdf_studio_engine() {
            Ok(resolved) => resolved,
            Err(msg) => {
                self.pdf_studio.debounce_task = None;
                self.pdf_studio.compiling = false;
                self.pdf_studio.document = None;
                self.pdf_studio.page_count = 0;
                self.pdf_studio.clear_page_cache();
                self.pdf_studio.error = Some(msg);
                cx.notify();
                return;
            }
        };
        self.pdf_studio.active_engine = engine_id;
        self.pdf_studio.config.pandoc_bin = self
            .resolved_engine("pandoc")
            .map(|tc| tc.binary_path);
        self.pdf_studio.config.typst_bin = self
            .resolved_engine("typst")
            .map(|tc| tc.binary_path);
        self.pdf_studio.config.workspace_root = Some(ws.root().to_path_buf());
        let items = self.collect_pdf_bundle_items();
        let non_typst_snapshot = (!uses_typst_bundle).then(|| self.primary_non_typst_snapshot()).flatten();
        if (uses_typst_bundle && items.is_empty()) || (!uses_typst_bundle && non_typst_snapshot.is_none()) {
            self.pdf_studio.debounce_task = None;
            self.pdf_studio.document = None;
            self.pdf_studio.page_count = 0;
            self.pdf_studio.clear_page_cache();
            self.pdf_studio.error = None;
            self.pdf_studio.compiling = false;
            cx.notify();
            return;
        }
        self.pdf_studio.config.pandoc_bin = self
            .resolved_engine("pandoc")
            .map(|tc| tc.binary_path);
        self.pdf_studio.config.typst_bin = self
            .resolved_engine("typst")
            .map(|tc| tc.binary_path);
        self.pdf_studio.config.workspace_root = Some(ws.root().to_path_buf());
        let mut resolver = build_typst_resolver(ws, None);
        if let Some(style_rel) = &self.pdf_studio.style_template {
            let style_id = DocumentId::from_path(style_rel);
            let existing = ws
                .buffer(&style_id)
                .map(folio_authoring::workspace::DocumentBuffer::text)
                .or_else(|| {
                    folio_authoring::workspace::read_workspace_doc_text(ws.root(), style_rel)
                });
            if let Some(src) = existing {
                let with_overrides = folio_authoring::typst::apply_span_overrides(
                    &src,
                    &self.pdf_studio.style_overrides,
                );
                let draft_style = crate::authoring::state::pdf_studio::update_style_typ(
                    &with_overrides,
                    &self.pdf_studio.config,
                );
                resolver
                    .open_buffers
                    .insert(style_rel.clone(), draft_style.into_bytes());
            }
        }
        let config = self.pdf_studio.config.clone();
        self.pdf_studio.compiling = true;
        self.pdf_studio.error = None;

        self.pdf_studio.debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;

            let (result, outline, elapsed_ms) = cx
                .background_executor()
                .spawn(async move {
                    let started = std::time::Instant::now();
                    let res = if uses_typst_bundle {
                        compile_bundle_items(engine.as_ref(), &items, &config, &resolver)
                    } else if let Some(snap) = non_typst_snapshot {
                        compile_snapshot_to_pdf_document(engine.as_ref(), &snap, &resolver)
                    } else {
                        unreachable!()
                    };
                    let outline = res
                        .as_ref()
                        .map(folio_authoring::typst::CompiledPdfDocument::extract_outline)
                        .unwrap_or_default();
                    #[expect(clippy::cast_possible_truncation)]
                    let ms = started.elapsed().as_millis().max(1) as u64;
                    (res, outline, ms)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if shell.pdf_studio.generation != generation {
                    return;
                }
                shell.pdf_studio.compiling = false;
                shell.pdf_studio.compile_history_ms.push(elapsed_ms);
                if shell.pdf_studio.compile_history_ms.len() > 12 {
                    shell.pdf_studio.compile_history_ms.remove(0);
                }
                shell.pdf_studio.clear_page_cache();
                match result {
                    Ok(doc) => {
                        let count = doc.page_count();
                        if count == 0 && !doc.diagnostics.is_empty() {
                            let error_diags: Vec<_> = doc
                                .diagnostics
                                .iter()
                                .filter(|d| d.severity() == Severity::Error)
                                .collect();
                            let source_diags: Vec<_> = if error_diags.is_empty() {
                                doc.diagnostics.iter().collect()
                            } else {
                                error_diags
                            };
                            let msgs: Vec<String> = source_diags
                                .into_iter()
                                .take(5)
                                .map(|d| {
                                    let base = shell.t(d.message()).to_string();
                                    let offset = d.span().start();
                                    if offset > 0 && offset <= doc.typst_source.len() {
                                        let prefix = &doc.typst_source[..offset];
                                        let line_no =
                                            prefix.bytes().filter(|&b| b == b'\n').count() + 1;
                                        let snippet = doc
                                            .typst_source
                                            .lines()
                                            .nth(line_no.saturating_sub(1))
                                            .unwrap_or("")
                                            .trim();
                                        format!("L{line_no}: {base} — {snippet}")
                                    } else {
                                        base
                                    }
                                })
                                .collect();
                            shell.pdf_studio.error = Some(msgs.join("\n"));
                            shell.pdf_studio.document = None;
                            shell.pdf_studio.outline_items.clear();
                            shell.pdf_studio.page_count = 0;
                        } else {
                            shell.pdf_studio.error = None;
                            shell.pdf_studio.page_count = count;
                            shell.pdf_studio.outline_items = outline;
                            shell.pdf_studio.document = Some(Arc::new(doc));
                            shell.request_pdf_pages(0..count.min(2), cx);
                        }
                    }
                    Err(err) => {
                        shell.pdf_studio.error = Some(err.to_string());
                        shell.pdf_studio.document = None;
                        shell.pdf_studio.outline_items.clear();
                        shell.pdf_studio.page_count = 0;
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn request_pdf_pages(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let zoom_pct = self.pdf_studio.zoom_pct;
        self.request_pdf_pages_at_zoom(range, zoom_pct, cx);
    }

    pub(crate) fn request_pdf_pages_at_zoom(
        &mut self,
        range: std::ops::Range<usize>,
        zoom_pct: u16,
        cx: &mut Context<Self>,
    ) {
        const MAX_CONCURRENT_RASTERS: usize = 4;

        let Some(doc) = self.pdf_studio.document.clone() else {
            return;
        };
        let total = self.pdf_studio.page_count;
        if total == 0 {
            return;
        }
        let generation = self.pdf_studio.generation;
        let start = range.start.saturating_sub(2);
        let end = (range.end + 4).min(total);
        self.pdf_studio.visible_range = start..end;
        self.pdf_studio.last_visible_span = end.saturating_sub(start);
        if range.start < total {
            self.pdf_studio.active_page_0 = range.start;
            self.doc_viewer.active_page = range.start;
        }

        for idx in start..end {
            if !self.doc_viewer.open
                && !self.pdf_studio.text_layers.contains_key(&idx)
                && !self.pdf_studio.text_in_flight.contains(&idx)
            {
                self.pdf_studio.text_in_flight.insert(idx);
                let doc_for_text = Arc::clone(&doc);
                cx.spawn(async move |this, cx| {
                    let layer_opt = cx
                        .background_executor()
                        .spawn(async move { doc_for_text.extract_page_text_layer(idx) })
                        .await;
                    let _ = this.update(cx, |shell, cx| {
                        if shell.pdf_studio.generation != generation {
                            return;
                        }
                        shell.pdf_studio.text_in_flight.remove(&idx);
                        if let Some(layer) = layer_opt {
                            shell.pdf_studio.text_layers.insert(idx, Arc::new(layer));
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            if self.pdf_studio.in_flight_pages.len() >= MAX_CONCURRENT_RASTERS {
                break;
            }
            let key = (idx, zoom_pct);
            if self.pdf_studio.page_cache.contains_key(&key)
                || self.pdf_studio.in_flight_pages.contains(&key)
                || self.pdf_studio.failed_pages.contains(&key)
            {
                continue;
            }
            self.pdf_studio.in_flight_pages.insert(key);
            let doc_ref = Arc::clone(&doc);
            let dpi = ((u32::from(zoom_pct.max(40)) * 144) / 100).clamp(72, 288) as u16;
            cx.spawn(async move |this, cx| {
                let png_opt = cx
                    .background_executor()
                    .spawn(async move { doc_ref.render_page_png(idx, dpi) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    if shell.pdf_studio.generation != generation {
                        return;
                    }
                    shell.pdf_studio.in_flight_pages.remove(&key);
                    if let Some(png) = png_opt {
                        let image = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                        shell.pdf_studio.cache_page(idx, zoom_pct, image);
                        cx.notify();
                    } else {
                        shell.pdf_studio.failed_pages.insert(key);
                    }
                });
            })
            .detach();
        }
    }

    pub(crate) fn request_pdf_thumbs(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        const MAX_CONCURRENT_THUMBS: usize = 4;
        const THUMB_DPI: u16 = 48;

        let Some(doc) = self.pdf_studio.document.clone() else {
            return;
        };
        let total = self.pdf_studio.page_count;
        if total == 0 {
            return;
        }
        let generation = self.pdf_studio.generation;
        let start = range.start;
        let end = range.end.min(total);

        for idx in start..end {
            if self.pdf_studio.in_flight_thumbs.len() >= MAX_CONCURRENT_THUMBS {
                break;
            }
            if self.pdf_studio.thumb_cache.contains_key(&idx)
                || self.pdf_studio.in_flight_thumbs.contains(&idx)
            {
                continue;
            }
            self.pdf_studio.in_flight_thumbs.insert(idx);
            let doc_ref = Arc::clone(&doc);
            cx.spawn(async move |this, cx| {
                let png_opt = cx
                    .background_executor()
                    .spawn(async move { doc_ref.render_page_png(idx, THUMB_DPI) })
                    .await;
                let _ = this.update(cx, |shell, cx| {
                    if shell.pdf_studio.generation != generation {
                        return;
                    }
                    shell.pdf_studio.in_flight_thumbs.remove(&idx);
                    if let Some(png) = png_opt {
                        let image = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                        shell.pdf_studio.cache_thumb(idx, image);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(crate) fn apply_pdf_preset(&mut self, preset: &str, cx: &mut Context<Self>) {
        match preset {
            "academic" => {
                self.pdf_studio.config.paper = PaperSize::A4;
                self.pdf_studio.config.margin = MarginPreset::Normal;
                self.pdf_studio.config.font_size_tenths = 110;
                self.pdf_studio.config.leading_hundredths = 140;
                self.pdf_studio.config.justify = true;
                self.pdf_studio.config.show_header = true;
                self.pdf_studio.config.show_page_numbers = true;
                self.pdf_studio.config.heading_style = HeadingStyle::Numbered;
            }
            "book" => {
                self.pdf_studio.config.paper = PaperSize::A4;
                self.pdf_studio.config.margin = MarginPreset::Wide;
                self.pdf_studio.config.font_size_tenths = 105;
                self.pdf_studio.config.leading_hundredths = 145;
                self.pdf_studio.config.justify = true;
                self.pdf_studio.config.show_header = true;
                self.pdf_studio.config.show_page_numbers = true;
                self.pdf_studio.config.heading_style = HeadingStyle::Editorial;
            }
            "report" => {
                self.pdf_studio.config.paper = PaperSize::Letter;
                self.pdf_studio.config.margin = MarginPreset::Normal;
                self.pdf_studio.config.font_size_tenths = 105;
                self.pdf_studio.config.leading_hundredths = 135;
                self.pdf_studio.config.justify = false;
                self.pdf_studio.config.show_header = true;
                self.pdf_studio.config.show_page_numbers = true;
                self.pdf_studio.config.heading_style = HeadingStyle::Underlined;
            }
            _ => {
                self.pdf_studio.config.paper = PaperSize::A4;
                self.pdf_studio.config.margin = MarginPreset::Narrow;
                self.pdf_studio.config.font_size_tenths = 100;
                self.pdf_studio.config.leading_hundredths = 130;
                self.pdf_studio.config.justify = false;
                self.pdf_studio.config.show_header = false;
                self.pdf_studio.config.show_page_numbers = false;
                self.pdf_studio.config.heading_style = HeadingStyle::Clean;
            }
        }
        self.recompile_pdf_studio(cx);
        cx.notify();
    }

}
