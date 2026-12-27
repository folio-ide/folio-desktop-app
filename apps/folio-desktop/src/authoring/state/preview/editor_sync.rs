use crate::authoring::pane_tree::PaneId;
use crate::authoring::preview::PreviewImageContext;
use crate::shell::FolioShell;
use folio_authoring::engines::generic_cli::{
    CliEngineDescriptor, CliInputMode, CliOutputKind, GenericCliEngine,
};
use folio_authoring::typst::TypstCliEngine;
use folio_extensions::infrastructure::engine_registry::{
    EngineInputMode, EngineOutputKind, EngineRegistryPackage,
};
use folio_kernel::{DocumentEngine, DocumentFormat};
use folio_settings::config::AutoSaveMode;
use gpui_kit::gpui::{Context, ScrollHandle, Window};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

impl FolioShell {
    pub(crate) fn on_editor_changed(
        &mut self,
        pane_id: PaneId,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc_id) = self
            .pane_tree
            .active_tab_of(pane_id)
            .filter(|tab| tab.is_document())
            .map(|tab| tab.document_id().clone())
        else {
            return;
        };
        if let Some(workspace) = &mut self.workspace
            && let Some(buffer) = workspace.buffer_mut(&doc_id)
        {
            if buffer.text() == text {
                return;
            }
            buffer.set_text(text);
            self.status_error = None;
            self.syncing_editor = true;
            for (other_pane, pe) in &self.pane_editors {
                if *other_pane != pane_id && pe.doc_id.as_ref() == Some(&doc_id) {
                    pe.editor.update(cx, |state, cx| {
                        state.set_value(text, window, cx);
                    });
                }
            }
            self.syncing_editor = false;
            let abs_path = self
                .workspace
                .as_ref()
                .map(|ws| ws.root().join(doc_id.as_str()));
            if let Some(path) = abs_path {
                self.notify_lsp_document(&path, text, false, cx);
            }
            if self.config.preview.auto_compile {
                let delay_ms = u64::from(self.config.preview.debounce_ms.clamp(20, 2000));
                let target_doc = doc_id.clone();
                self.preview_debounce_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(delay_ms))
                        .await;
                    let _ = this.update(cx, |shell, cx| {
                        shell.refresh_preview_for_doc(&target_doc, cx);
                        cx.notify();
                    });
                }));
            }
            if self.pdf_studio.open || self.doc_viewer_open {
                let rel_path = std::path::Path::new(doc_id.as_str());
                let is_studio_doc = self.pdf_studio.style_template.as_deref() == Some(rel_path)
                    || self.pdf_studio.entry_typ.as_deref() == Some(rel_path)
                    || self
                        .pdf_studio
                        .entries
                        .iter()
                        .any(|e| e.relative_path.as_path() == rel_path)
                    || matches!(
                        rel_path.extension().and_then(|e| e.to_str()),
                        Some("typ" | "md")
                    );
                if is_studio_doc {
                    self.recompile_pdf_studio(cx);
                }
            }
            if self.config.editor.effective_auto_save_mode() == AutoSaveMode::AfterDelay {
                let delay_ms = u64::from(self.config.editor.auto_save_delay_ms.clamp(250, 10_000));
                self.autosave_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(delay_ms))
                        .await;
                    let _ = this.update(cx, |shell, cx| {
                        shell.save_all_dirty_buffers(cx);
                    });
                }));
            }
            self.schedule_edit_prediction(&doc_id, pane_id, cx);
            cx.notify();
        }
    }

    pub(crate) fn set_preview_zoom(
        &mut self,
        next_pct: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clamped = next_pct.clamp(25, 250);
        self.preview_zoom_pct = clamped;
        self.syncing_preview_zoom = true;
        self.preview_zoom_input.update(cx, |state, cx| {
            state.set_value(clamped.to_string(), window, cx);
        });
        self.syncing_preview_zoom = false;
        cx.notify();
    }

    pub(crate) fn build_preview_image_context(
        &self,
        doc_dir: Option<PathBuf>,
        workspace_root: Option<PathBuf>,
        scroll_handle: ScrollHandle,
        cx: &Context<Self>,
    ) -> PreviewImageContext {
        let ent_out = cx.entity();
        let ent_in = cx.entity();
        let ent_reset = cx.entity();
        let ent_pages = cx.entity();
        let ent_send_err = cx.entity();
        let ent_mode_md = cx.entity();
        let ent_mode_eng = cx.entity();
        let is_markdown_doc = self
            .active_doc()
            .as_ref()
            .and_then(|id| self.workspace.as_ref().and_then(|ws| ws.snapshot(id)))
            .is_some_and(|snap| snap.format() == &DocumentFormat::MARKDOWN);
        PreviewImageContext {
            doc_dir,
            workspace_root,
            remote_images: Arc::clone(&self.markdown_remote_images),
            typst_blocks: Arc::clone(&self.typst_block_cache),
            scroll_handle,
            font_family: self.config.preview.font_family.clone(),
            font_size_px: self.config.preview.font_size_px,
            zoom_pct: self.preview_zoom_pct,
            zoom_input: Some(self.preview_zoom_input.clone()),
            on_zoom_out: Some(Rc::new(move |_, window, app| {
                ent_out.update(app, |this, cx| {
                    let next = this.preview_zoom_pct.saturating_sub(25);
                    this.set_preview_zoom(next, window, cx);
                });
            })),
            on_zoom_in: Some(Rc::new(move |_, window, app| {
                ent_in.update(app, |this, cx| {
                    let next = this.preview_zoom_pct.saturating_add(25);
                    this.set_preview_zoom(next, window, cx);
                });
            })),
            on_zoom_reset: Some(Rc::new(move |_, window, app| {
                ent_reset.update(app, |this, cx| {
                    this.set_preview_zoom(100, window, cx);
                });
            })),
            pdf_scroll_handle: self.preview_pdf_scroll.clone(),
            lazy_pdf_pages: Arc::clone(&self.preview_pdf_cache),
            on_request_pdf_pages: Some(Rc::new(move |doc_id, range, app| {
                ent_pages.update(app, |this, cx| {
                    this.request_editor_preview_pages(&doc_id, range, cx);
                });
            })),
            on_send_error_to_agent: Some(Rc::new(move |err_text, window, app| {
                ent_send_err.update(app, |this, cx| {
                    this.send_diagnostics_to_active_agent(&err_text, window, cx);
                });
            })),
            is_markdown_doc,
            markdown_engine_preview: self.markdown_engine_preview,
            on_select_markdown_mode: Some(Rc::new(move |_, _, app| {
                ent_mode_md.update(app, |this, cx| {
                    if this.markdown_engine_preview {
                        this.markdown_engine_preview = false;
                        this.refresh_preview_for_active(cx);
                        cx.notify();
                    }
                });
            })),
            on_select_engine_mode: Some(Rc::new(move |_, _, app| {
                ent_mode_eng.update(app, |this, cx| {
                    if !this.markdown_engine_preview {
                        this.markdown_engine_preview = true;
                        this.refresh_preview_for_active(cx);
                        cx.notify();
                    }
                });
            })),
        }
    }

    pub(crate) fn build_preview_engine(&self, pkg: &EngineRegistryPackage) -> Arc<dyn DocumentEngine> {
        let bin_slot = self.engine_binary_slot(&pkg.id);
        let ws_root = Arc::clone(&self.active_workspace_root);
        if pkg.id == "typst" {
            return Arc::new(TypstCliEngine::from_shared(bin_slot, ws_root));
        }
        let formats = pkg
            .extensions
            .iter()
            .map(|ext| DocumentFormat::from_path(Path::new(&format!("doc.{ext}"))))
            .collect();
        let descriptor = CliEngineDescriptor {
            id: pkg.id.clone(),
            formats,
            extensions: pkg.extensions.clone(),
            input_mode: match pkg.invocation.input_mode {
                EngineInputMode::Stdin => CliInputMode::Stdin,
                EngineInputMode::TempFile => CliInputMode::TempFile,
            },
            output_kind: match pkg.invocation.output_kind {
                EngineOutputKind::SvgPages => CliOutputKind::SvgPages,
                EngineOutputKind::Pdf => CliOutputKind::Pdf,
                EngineOutputKind::Html => CliOutputKind::Html,
            },
            preview_args: pkg.invocation.preview_args.clone(),
            export_pdf_args: pkg.invocation.export_pdf_args.clone(),
        };
        Arc::new(GenericCliEngine::from_shared(descriptor, bin_slot, ws_root))
    }
}
