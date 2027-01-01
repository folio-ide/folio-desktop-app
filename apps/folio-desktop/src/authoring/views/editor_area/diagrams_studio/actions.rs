use super::svg::{
    compute_fit_zoom_pct, detect_diagram_dimensions, find_drawio_executable,
    sanitize_diagram_stem, svg_to_png,
};
use folio_authoring::workspace::{
    DiagramBundleEntry, delete_diagram_bundle, ensure_diagrams_dir, open_external_url,
    read_diagram_bytes, read_file_text, save_diagram_bundle,
};
use super::{DiagramKind, DiagramOutputFormat, DiagramsRightTab};
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::{Context, Window};
use std::path::PathBuf;

struct DiagramRenderOutput {
    path: PathBuf,
    dims: Option<(f32, f32)>,
    bytes: Vec<u8>,
}

impl FolioShell {
    /// Opens the native Diagrams Studio view.
    pub(crate) fn open_diagrams_studio(&mut self, cx: &mut Context<Self>) {
        self.diagrams.open = true;
        self.charts.open = false;
        self.bibliography.open = false;
        self.project_settings_open = false;
        self.assets_catalog.open = false;
        self.doc_viewer.open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        cx.notify();
    }

    /// Renders the active diagram source natively in Rust (`merman` or `plantuml-core`) and caches the preview.
    pub(crate) fn render_diagram(&mut self, cx: &mut Context<Self>) {
        let source = self.diagrams.source_input.read(cx).value().to_string();
        if source.trim().is_empty() {
            return;
        }
        let kind = self.diagrams.engine;
        let fmt = self.diagrams.output_format;
        let ext = fmt.slug().to_owned();

        self.diagrams.right_tab = DiagramsRightTab::Preview;
        self.diagrams.rendering = true;
        self.diagrams.error = None;
        self.diagrams.status_note = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result: Result<DiagramRenderOutput, String> = cx
                .background_executor()
                .spawn(async move {
                    let bytes = match (kind, fmt) {
                        (DiagramKind::Mermaid, DiagramOutputFormat::Svg) => {
                            folio_authoring::typst::render_text_diagram_svg(
                                folio_authoring::typst::TextDiagramKind::Mermaid,
                                &source,
                            )?
                            .into_bytes()
                        }
                        (DiagramKind::Mermaid, DiagramOutputFormat::Png) => {
                            let svg = folio_authoring::typst::render_text_diagram_svg(
                                folio_authoring::typst::TextDiagramKind::Mermaid,
                                &source,
                            )?;
                            svg_to_png(&svg)?
                        }
                        (DiagramKind::PlantUml, DiagramOutputFormat::Svg) => {
                            folio_authoring::typst::render_text_diagram_svg(
                                folio_authoring::typst::TextDiagramKind::PlantUml,
                                &source,
                            )?
                            .into_bytes()
                        }
                        (DiagramKind::PlantUml, DiagramOutputFormat::Png) => {
                            let svg = folio_authoring::typst::render_text_diagram_svg(
                                folio_authoring::typst::TextDiagramKind::PlantUml,
                                &source,
                            )?;
                            svg_to_png(&svg)?
                        }
                    };
                    let temp_path = folio_authoring::workspace::write_temp_diagram_preview(
                        &bytes,
                        &ext,
                    )
                    .map_err(|e| format!("Failed writing preview file: {e}"))?;
                    let dims = detect_diagram_dimensions(&temp_path, &bytes, &ext);
                    Ok(DiagramRenderOutput {
                        path: temp_path,
                        dims,
                        bytes,
                    })
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.diagrams.rendering = false;
                match result {
                    Ok(DiagramRenderOutput { path, dims, bytes }) => {
                        shell.diagrams.preview_path = Some(path);
                        shell.diagrams.preview_dims = dims;
                        shell.diagrams.preview_bytes = Some(bytes);
                        shell.diagrams.zoom_pct = compute_fit_zoom_pct(dims, 720.0, 560.0);
                        shell.diagrams.error = None;
                    }
                    Err(err) => {
                        shell.diagrams.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_diagram_to_assets(&mut self, cx: &mut Context<Self>) {
        let Some(bytes) = self.diagrams.preview_bytes.as_ref() else {
            return;
        };
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let raw_name = self.diagrams.filename_input.read(cx).value().trim().to_owned();
        let stem = sanitize_diagram_stem(&raw_name);
        let source_text = self.diagrams.source_input.read(cx).value().to_string();
        let source_ext = match self.diagrams.engine {
            DiagramKind::Mermaid => "mmd",
            DiagramKind::PlantUml => "puml",
        };
        let img_ext = self.diagrams.output_format.slug();
        match save_diagram_bundle(ws.root(), &stem, source_ext, &source_text, img_ext, bytes) {
            Ok(entry) => {
                let rel_path = entry.primary_rel.to_string_lossy().into_owned();
                self.diagrams.status_note = Some(
                    self.t(
                        &LocalizedMessage::new(keys::IDE_DIAGRAMS_SAVED_NOTE)
                            .with_arg("path", rel_path),
                    )
                    .to_string(),
                );
                self.diagrams.error = None;
                self.sync_explorer_tree(cx);
                self.refresh_assets_catalog_if_open();
            }
            Err(err) => {
                self.diagrams.error = Some(format!("Failed saving diagram: {err}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn create_diagrams_dir(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        match ensure_diagrams_dir(ws.root()) {
            Ok(_) => {
                self.diagrams.error = None;
                self.sync_explorer_tree(cx);
                cx.notify();
            }
            Err(err) => {
                self.diagrams.error = Some(format!("Failed creating assets/diagrams/: {err}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn load_diagram_bundle(
        &mut self,
        entry: DiagramBundleEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if entry.source_ext.as_deref() == Some("drawio")
            && let Some(src_path) = entry.source_path.clone()
        {
            self.open_drawio_action(Some(src_path), cx);
            return;
        }
        if let Some(src_path) = entry.source_path.as_ref()
            && let Some(src_text) = read_file_text(src_path)
        {
            self.diagrams.engine = match entry.source_ext.as_deref() {
                Some("puml" | "plantuml") => DiagramKind::PlantUml,
                _ => DiagramKind::Mermaid,
            };
            self.diagrams.source_input.update(cx, |state, cx| {
                state.set_value(&src_text, window, cx);
            });
            self.diagrams.filename_input.update(cx, |state, cx| {
                state.set_value(&entry.name, window, cx);
            });
        }
        let Some(img_path) = entry.image_path else {
            self.diagrams.right_tab = DiagramsRightTab::Preview;
            self.render_diagram(cx);
            return;
        };
        let Ok(bytes) = read_diagram_bytes(&img_path) else {
            self.diagrams.error = Some(format!("Failed reading {}", img_path.display()));
            cx.notify();
            return;
        };
        let ext = img_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("svg")
            .to_ascii_lowercase();
        let dims = detect_diagram_dimensions(&img_path, &bytes, &ext);
        self.diagrams.output_format = if ext == "png" {
            DiagramOutputFormat::Png
        } else {
            DiagramOutputFormat::Svg
        };
        self.diagrams.saved_preview_path = Some(img_path);
        self.diagrams.saved_preview_dims = dims;
        self.diagrams.saved_zoom_pct = compute_fit_zoom_pct(dims, 720.0, 560.0);
        self.diagrams.right_tab = DiagramsRightTab::Saved;
        self.diagrams.error = None;
        cx.notify();
    }

    pub(crate) fn delete_diagram_bundle_action(
        &mut self,
        entry: DiagramBundleEntry,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        if let Err(err) = delete_diagram_bundle(ws.root(), &entry) {
            self.diagrams.error = Some(format!("Failed deleting diagram: {err}"));
        } else {
            if self.diagrams.saved_preview_path.as_ref() == entry.image_path.as_ref() {
                self.diagrams.saved_preview_path = None;
                self.diagrams.saved_preview_dims = None;
            }
            self.diagrams.error = None;
            self.sync_explorer_tree(cx);
            self.refresh_assets_catalog_if_open();
        }
        cx.notify();
    }

    pub(crate) fn open_drawio_action(
        &mut self,
        target_file: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if let Some(bin) = find_drawio_executable() {
            let working_dir = self
                .workspace
                .as_ref()
                .map(|ws| ws.root().join("assets").join("diagrams"));
            if let Err(err) = folio_authoring::workspace::launch_executable(
                &bin,
                target_file.as_deref(),
                working_dir.as_deref(),
            ) {
                self.diagrams.error = Some(format!("Failed launching draw.io: {err}"));
                cx.notify();
            }
        } else if let Err(err) = open_external_url("https://app.diagrams.net") {
            self.diagrams.error = Some(format!("Failed opening draw.io: {err}"));
            cx.notify();
        }
    }
}
