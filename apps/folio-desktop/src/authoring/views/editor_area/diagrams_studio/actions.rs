use super::svg::{
    compute_fit_zoom_pct, detect_diagram_dimensions, find_drawio_executable,
    sanitize_diagram_stem, svg_to_png,
};
use folio_authoring::workspace::open_external_url;
use super::{DiagramKind, DiagramOutputFormat, DiagramsRightTab};
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::Context;
use std::path::PathBuf;

struct DiagramRenderOutput {
    path: PathBuf,
    dims: Option<(f32, f32)>,
    bytes: Vec<u8>,
}

impl FolioShell {
    /// Opens the native Diagrams Studio view.
    pub(crate) fn open_diagrams_studio(&mut self, cx: &mut Context<Self>) {
        self.diagrams_studio_open = true;
        self.bibliography_studio_open = false;
        self.project_settings_open = false;
        self.assets_catalog_open = false;
        self.doc_viewer_open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        cx.notify();
    }

    /// Renders the active diagram source natively in Rust (`merman` or `plantuml-core`) and caches the preview.
    pub(crate) fn render_diagram(&mut self, cx: &mut Context<Self>) {
        let source = self.diagrams_source_input.read(cx).value().to_string();
        if source.trim().is_empty() {
            return;
        }
        let kind = self.diagrams_engine;
        let fmt = self.diagrams_output_format;
        let ext = fmt.slug().to_owned();

        self.diagrams_right_tab = DiagramsRightTab::Preview;
        self.diagrams_rendering = true;
        self.diagrams_error = None;
        self.diagrams_status_note = None;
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
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis());
                    let temp_path = std::env::temp_dir()
                        .join(format!("folio-diagram-{}-{stamp}.{ext}", std::process::id()));
                    std::fs::write(&temp_path, &bytes)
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
                shell.diagrams_rendering = false;
                match result {
                    Ok(DiagramRenderOutput { path, dims, bytes }) => {
                        shell.diagrams_preview_path = Some(path);
                        shell.diagrams_preview_dims = dims;
                        shell.diagrams_preview_bytes = Some(bytes);
                        shell.diagrams_zoom_pct = compute_fit_zoom_pct(dims, 720.0, 560.0);
                        shell.diagrams_error = None;
                    }
                    Err(err) => {
                        shell.diagrams_error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_diagram_to_assets(&mut self, cx: &mut Context<Self>) {
        let Some(bytes) = self.diagrams_preview_bytes.as_ref() else {
            return;
        };
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let raw_name = self.diagrams_filename_input.read(cx).value().trim().to_owned();
        let stem = sanitize_diagram_stem(&raw_name);
        let ext = self.diagrams_output_format.slug();
        let rel_path = format!("assets/diagrams/{stem}.{ext}");
        let abs_path = ws.root().join(&rel_path);
        if let Some(parent) = abs_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&abs_path, bytes) {
            Ok(()) => {
                self.diagrams_status_note = Some(
                    self.t(
                        &LocalizedMessage::new(keys::IDE_DIAGRAMS_SAVED_NOTE)
                            .with_arg("path", rel_path),
                    )
                    .to_string(),
                );
                self.diagrams_error = None;
                self.sync_explorer_tree(cx);
                self.refresh_assets_catalog_if_open();
            }
            Err(err) => {
                self.diagrams_error = Some(format!("Failed saving diagram: {err}"));
            }
        }
        cx.notify();
    }

    pub(crate) fn create_diagrams_dir(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let dir = ws.root().join("assets").join("diagrams");
        match std::fs::create_dir_all(&dir) {
            Ok(()) => {
                self.diagrams_error = None;
                self.sync_explorer_tree(cx);
                cx.notify();
            }
            Err(err) => {
                self.diagrams_error = Some(format!("Failed creating assets/diagrams/: {err}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn load_diagram_from_assets(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let is_raw_drawio = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("drawio"));
        if is_raw_drawio {
            self.open_drawio_action(Some(path), cx);
            return;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            self.diagrams_error = Some(format!("Failed reading {}", path.display()));
            cx.notify();
            return;
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("svg")
            .to_ascii_lowercase();
        let dims = detect_diagram_dimensions(&path, &bytes, &ext);
        self.diagrams_saved_preview_path = Some(path);
        self.diagrams_saved_preview_dims = dims;
        self.diagrams_saved_zoom_pct = compute_fit_zoom_pct(dims, 720.0, 560.0);
        self.diagrams_right_tab = DiagramsRightTab::Saved;
        self.diagrams_error = None;
        cx.notify();
    }

    pub(crate) fn open_drawio_action(
        &mut self,
        target_file: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if let Some(bin) = find_drawio_executable() {
            let mut cmd = std::process::Command::new(bin);
            if let Some(file) = target_file {
                cmd.arg(file);
            } else if let Some(ws) = self.workspace.as_ref() {
                let dir = ws.root().join("assets").join("diagrams");
                if dir.is_dir() {
                    cmd.current_dir(dir);
                }
            }
            if let Err(err) = cmd.spawn() {
                self.diagrams_error = Some(format!("Failed launching draw.io: {err}"));
                cx.notify();
            }
        } else if let Err(err) = open_external_url("https://app.diagrams.net") {
            self.diagrams_error = Some(format!("Failed opening draw.io: {err}"));
            cx.notify();
        }
    }
}
