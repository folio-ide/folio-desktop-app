//! Presentation/application state for the Authoring bounded context.

mod editor_sync;
mod lazy_pdf;
mod media;

use crate::authoring::preview::{
    MarkdownSegment, PreviewContent,
    extract_remote_image_urls, parse_markdown_segments,
};
use crate::shell::FolioShell;
use folio_authoring::typst::{
    discover_style_template, pandoc_markdown_to_typst, wrap_chapter_with_style,
};
use folio_extensions::infrastructure::engine_registry::find_engine_for_extension;
use folio_intelligence::analyzer::default_analyzer;
use folio_kernel::{
    Analyzer as _, DocumentFormat, DocumentId, DocumentSnapshot,
    WorkspaceFileResolver,
};
use gpui_kit::gpui::Context;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::build_typst_resolver;

impl FolioShell {
    pub(crate) fn refresh_preview_for_active(&mut self, cx: &mut Context<Self>) {
        let Some(doc_id) = self.active_doc() else {
            self.preview = PreviewContent::Empty;
            self.diagnostics.clear();
            return;
        };
        self.refresh_preview_for_doc(&doc_id, cx);
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn refresh_preview_for_doc(&mut self, doc_id: &DocumentId, cx: &mut Context<Self>) {
        let is_active = self.active_doc().as_ref() == Some(doc_id);
        let Some(workspace) = &self.workspace else {
            if is_active {
                self.preview = PreviewContent::Error {
                    summary: "No workspace open".to_owned(),
                    detail: "Open a folder or project to preview documents.".to_owned(),
                };
                self.diagnostics.clear();
            }
            return;
        };
        let Some(snapshot) = workspace.snapshot(doc_id) else {
            if is_active {
                self.preview = PreviewContent::Error {
                    summary: "Document not loaded".to_owned(),
                    detail: "The active document could not be read from the workspace."
                        .to_owned(),
                };
            }
            return;
        };

        if snapshot.format() == &DocumentFormat::MARKDOWN {
            let text = snapshot.text().to_owned();
            let urls = extract_remote_image_urls(&text);
            let segments: Arc<[MarkdownSegment]> = parse_markdown_segments(&text).into();
            let preview_enabled = self.config.preview.fetch_remote_images;
            let typst_blocks_enabled = self.config.preview.render_typst_blocks;
            let blocks: Vec<(String, String)> = if typst_blocks_enabled {
                segments
                    .iter()
                    .filter_map(|seg| match seg {
                        MarkdownSegment::TypstBlock { key, source } => {
                            Some((key.clone(), source.clone()))
                        }
                        MarkdownSegment::Markdown(_)
                        | MarkdownSegment::CenteredMarkdown(_)
                        | MarkdownSegment::CenteredImage { .. }
                        | MarkdownSegment::HtmlBlock(_) => None,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let content = PreviewContent::Markdown(segments);
            self.doc_previews.insert(doc_id.clone(), content.clone());
            if is_active {
                self.preview = content;
            }
            let doc_dir = snapshot.path().parent().map(Path::to_path_buf);
            let resolver_arc: Arc<dyn WorkspaceFileResolver> =
                Arc::new(build_typst_resolver(workspace, doc_dir));
            let ws_root = workspace.root().to_path_buf();
            let analyzer_cfg = self.config.analyzer.clone();
            let diags: Vec<folio_kernel::Diagnostic> = default_analyzer()
                .analyze(&snapshot, resolver_arc.as_ref(), &[])
                .into_iter()
                .filter(|d| match d.code().as_str() {
                    "folio.broken_link" => analyzer_cfg.broken_link_rule,
                    "folio.missing_asset" => analyzer_cfg.missing_asset_rule,
                    "folio.format_mismatch" => analyzer_cfg.format_mismatch_rule,
                    "folio.unclosed_block" => analyzer_cfg.unclosed_block_rule,
                    "folio.non_portable_path" => analyzer_cfg.non_portable_path_rule,
                    _ => true,
                })
                .collect();
            if is_active {
                let prefix = format!("{}:", doc_id.as_str());
                let active_keys: std::collections::HashSet<String> = diags
                    .iter()
                    .filter(|d| d.code().as_str() == "folio.typst_block_error")
                    .map(|d| format!("{}:{}:{}", d.document_id().as_str(), d.span().start(), d.span().end()))
                    .collect();
                self.notified_typst_block_keys
                    .retain(|k| !k.starts_with(&prefix) || active_keys.contains(k));
                for d in &diags {
                    if d.code().as_str() == "folio.typst_block_error" {
                        let k = format!(
                            "{}:{}:{}",
                            d.document_id().as_str(),
                            d.span().start(),
                            d.span().end()
                        );
                        if self.notified_typst_block_keys.insert(k) {
                            self.pending_typst_block_toasts.push_back(d.clone());
                        }
                    }
                }
                let active_img_keys: std::collections::HashSet<String> = diags
                    .iter()
                    .filter(|d| {
                        matches!(
                            d.code().as_str(),
                            "folio.remote_image"
                                | "folio.outside_project_image"
                                | "folio.missing_asset"
                        )
                    })
                    .map(|d| {
                        format!(
                            "{}:{}:{}:{}",
                            d.code().as_str(),
                            d.document_id().as_str(),
                            d.span().start(),
                            d.span().end()
                        )
                    })
                    .collect();
                self.notified_image_issue_keys
                    .retain(|k| !k.contains(&format!(":{prefix}")) || active_img_keys.contains(k));
                for d in &diags {
                    if matches!(
                        d.code().as_str(),
                        "folio.remote_image"
                            | "folio.outside_project_image"
                            | "folio.missing_asset"
                    ) {
                        let k = format!(
                            "{}:{}:{}:{}",
                            d.code().as_str(),
                            d.document_id().as_str(),
                            d.span().start(),
                            d.span().end()
                        );
                        if self.notified_image_issue_keys.insert(k) {
                            self.pending_image_issue_toasts.push_back(d.clone());
                        }
                    }
                }
                let active_cite_keys: std::collections::HashSet<String> = diags
                    .iter()
                    .filter(|d| d.code().as_str() == "folio.missing_citation")
                    .map(|d| format!("{}:{}:{}", d.document_id().as_str(), d.span().start(), d.span().end()))
                    .collect();
                self.notified_citation_keys
                    .retain(|k| !k.starts_with(&prefix) || active_cite_keys.contains(k));
                for d in &diags {
                    if d.code().as_str() == "folio.missing_citation" {
                        let k = format!(
                            "{}:{}:{}",
                            d.document_id().as_str(),
                            d.span().start(),
                            d.span().end()
                        );
                        if self.notified_citation_keys.insert(k) {
                            self.pending_citation_toasts.push_back(d.clone());
                        }
                    }
                }
                self.diagnostics = diags;
                self.sync_all_editor_diagnostics(cx);
            }
            if self.markdown_engine_preview {
                let Some(pandoc_tc) = self.resolved_engine("pandoc") else {
                    let missing = PreviewContent::MissingEngine {
                        engine_id: "pandoc".to_owned(),
                        engine_name: "Pandoc".to_owned(),
                    };
                    self.doc_previews.insert(doc_id.clone(), missing.clone());
                    if is_active {
                        self.preview = missing;
                    }
                    return;
                };
                let Some(typst_pkg) = find_engine_for_extension(&self.engines.catalog, "typ").cloned() else {
                    return;
                };
                if self.resolved_engine("typst").is_none() {
                    let missing = PreviewContent::MissingEngine {
                        engine_id: typst_pkg.id,
                        engine_name: typst_pkg.name,
                    };
                    self.doc_previews.insert(doc_id.clone(), missing.clone());
                    if is_active {
                        self.preview = missing;
                    }
                    return;
                }

                let existing_pages = self
                    .doc_previews
                    .get(doc_id)
                    .is_some_and(|p| matches!(p, PreviewContent::Pages(_) | PreviewContent::LazyPdf { .. }));
                if !existing_pages {
                    self.doc_previews
                        .insert(doc_id.clone(), PreviewContent::Compiling);
                    if is_active {
                        self.preview = PreviewContent::Compiling;
                    }
                }
                let doc_rel = snapshot
                    .path()
                    .strip_prefix(&ws_root)
                    .unwrap_or_else(|_| snapshot.path());
                match pandoc_markdown_to_typst(
                    &pandoc_tc.binary_path,
                    snapshot.text(),
                    doc_rel.parent(),
                    Some(resolver_arc.as_ref()),
                ) {
                    Ok(typst_body) => {
                        let wrapped = if let Some(style_rel) =
                            discover_style_template(&ws_root, None)
                            && let Some(style_src) =
                                folio_authoring::workspace::read_workspace_doc_text(
                                    &ws_root, &style_rel,
                                )
                        {
                            wrap_chapter_with_style(doc_rel, &typst_body, &style_rel, &style_src)
                        } else {
                            typst_body
                        };
                        let typ_snapshot = DocumentSnapshot::new(
                            snapshot.id().clone(),
                            PathBuf::from("__folio_pandoc_preview__.typ"),
                            DocumentFormat::TYPST,
                            snapshot.revision(),
                            wrapped,
                        );
                        self.spawn_lazy_pdf_preview_compile(
                            doc_id,
                            &typst_pkg,
                            typ_snapshot,
                            resolver_arc,
                            cx,
                        );
                    }
                    Err(err) => {
                        let error = PreviewContent::Error {
                            summary: "Pandoc conversion failed".to_owned(),
                            detail: err.to_string(),
                        };
                        self.doc_previews.insert(doc_id.clone(), error.clone());
                        if is_active {
                            self.preview = error;
                        }
                    }
                }
                return;
            }
            if preview_enabled {
                for url in urls {
                    self.ensure_markdown_image_loaded(&url, cx);
                }
            }
            for (key, source) in blocks {
                self.ensure_typst_block_compiled(key, &source, cx);
            }
            return;
        }

        let ext = snapshot
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if let Some(pkg) = find_engine_for_extension(&self.engines.catalog, ext).cloned() {
            if self.resolved_engine(&pkg.id).is_none() {
                let missing = PreviewContent::MissingEngine {
                    engine_id: pkg.id,
                    engine_name: pkg.name,
                };
                self.doc_previews.insert(doc_id.clone(), missing.clone());
                if is_active {
                    self.preview = missing;
                }
                return;
            }
            let existing_pages = self
                .doc_previews
                .get(doc_id)
                .is_some_and(|p| matches!(p, PreviewContent::Pages(_) | PreviewContent::LazyPdf { .. }));
            if !existing_pages {
                self.doc_previews
                    .insert(doc_id.clone(), PreviewContent::Compiling);
                if is_active {
                    self.preview = PreviewContent::Compiling;
                }
            }
            let doc_dir = snapshot.path().parent().map(Path::to_path_buf);
            let resolver: Arc<dyn WorkspaceFileResolver> =
                Arc::new(build_typst_resolver(workspace, doc_dir));
            let compiled_snapshot = if pkg.id == "typst"
                && let Some(style_rel) = discover_style_template(workspace.root(), None)
                && let Some(style_src) = folio_authoring::workspace::read_workspace_doc_text(
                    workspace.root(),
                    &style_rel,
                )
            {
                let doc_rel = snapshot
                    .path()
                    .strip_prefix(workspace.root())
                    .unwrap_or_else(|_| snapshot.path());
                let wrapped =
                    wrap_chapter_with_style(doc_rel, snapshot.text(), &style_rel, &style_src);
                if wrapped == snapshot.text() {
                    snapshot
                } else {
                    DocumentSnapshot::new(
                        snapshot.id().clone(),
                        snapshot.path().to_path_buf(),
                        snapshot.format().clone(),
                        snapshot.revision(),
                        wrapped,
                    )
                }
            } else {
                snapshot
            };
            self.spawn_lazy_pdf_preview_compile(doc_id, &pkg, compiled_snapshot, resolver, cx);
            return;
        }

        let unsupported = PreviewContent::Error {
            summary: if ext.is_empty() {
                "Unsupported file format".to_owned()
            } else {
                format!("Unsupported file format (.{ext})")
            },
            detail: if ext.is_empty() {
                "This file has no extension and no preview engine is registered for it.".to_owned()
            } else {
                format!("No preview engine is registered for '.{ext}' files.")
            },
        };
        self.doc_previews
            .insert(doc_id.clone(), unsupported.clone());
        if is_active {
            self.preview = unsupported;
        }
    }

}

pub(crate) fn insert_lru_bounded<V>(
    map: &mut std::collections::HashMap<String, V>,
    lru: &mut std::collections::VecDeque<String>,
    key: String,
    value: V,
    max_entries: usize,
) -> Vec<String> {
    lru.retain(|existing| existing != &key);
    lru.push_back(key.clone());
    map.insert(key, value);
    let mut evicted = Vec::new();
    while lru.len() > max_entries {
        if let Some(oldest) = lru.pop_front() {
            map.remove(&oldest);
            evicted.push(oldest);
        }
    }
    evicted
}
