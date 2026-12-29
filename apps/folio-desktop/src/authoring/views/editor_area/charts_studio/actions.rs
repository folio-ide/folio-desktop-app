use super::ChartsRightTab;
use crate::authoring::views::editor_area::diagrams_studio::svg::sanitize_diagram_stem;
use crate::shell::FolioShell;
use folio_authoring::charts::{
    ChartBundleEntry, ChartKind, ChartOutputFormat, ChartSpec, ChartThemePreset,
    delete_chart_bundle, render_chart_png, render_chart_svg, save_chart_bundle,
};
use folio_authoring::workspace::{read_file_text, write_file_bytes, write_temp_diagram_preview};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::{Context, Window};

impl FolioShell {
    /// Opens the Charts Studio view and renders the active chart preview.
    pub(crate) fn open_charts_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.charts.open = true;
        self.diagrams.open = false;
        self.bibliography.open = false;
        self.assets_catalog.open = false;
        self.project_settings_open = false;
        self.doc_viewer.open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        self.sync_chart_inputs_from_spec(window, cx);
        self.render_chart_preview(cx);
        cx.notify();
    }

    pub(super) fn sync_chart_inputs_from_spec(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Ok(pretty) = self.charts.spec.to_pretty_json() {
            self.charts.json_input.update(cx, |st, cx| {
                st.set_value(&pretty, window, cx);
            });
        }
        let title = self.charts.spec.title.clone();
        self.charts.title_input.update(cx, |st, cx| {
            st.set_value(&title, window, cx);
        });
        let w = self.charts.spec.width_px.to_string();
        self.charts.width_input.update(cx, |st, cx| {
            st.set_value(&w, window, cx);
        });
        let h = self.charts.spec.height_px.to_string();
        self.charts.height_input.update(cx, |st, cx| {
            st.set_value(&h, window, cx);
        });
    }

    pub(super) fn render_chart_preview(&mut self, cx: &mut Context<Self>) {
        match render_chart_svg(&self.charts.spec) {
            Ok(svg) => {
                let bytes = svg.into_bytes();
                match write_temp_diagram_preview(&bytes, "svg") {
                    Ok(path) => {
                        self.charts.preview_path = Some(path);
                        self.charts.preview_bytes = Some(bytes);
                        self.charts.error = None;
                    }
                    Err(err) => {
                        self.charts.error = Some(format!("Failed writing chart preview: {err}"));
                    }
                }
            }
            Err(err) => {
                self.charts.error = Some(err);
            }
        }
        cx.notify();
    }

    pub(super) fn select_chart_kind(
        &mut self,
        kind: ChartKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = self.charts.spec.theme;
        let width_px = self.charts.spec.width_px;
        let height_px = self.charts.spec.height_px;
        let transparent_bg = self.charts.spec.transparent_bg;
        let mut next = ChartSpec::sample(kind);
        next.theme = theme;
        next.width_px = width_px;
        next.height_px = height_px;
        next.transparent_bg = transparent_bg;
        self.charts.spec = next;
        self.sync_chart_inputs_from_spec(window, cx);
        self.render_chart_preview(cx);
    }

    pub(super) fn select_chart_theme(
        &mut self,
        theme: ChartThemePreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.charts.spec.theme = theme;
        self.sync_chart_inputs_from_spec(window, cx);
        self.render_chart_preview(cx);
    }

    pub(super) fn apply_chart_controls_and_json(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_json = self.charts.json_input.read(cx).value().to_string();
        match ChartSpec::from_json(&raw_json) {
            Ok(mut parsed) => {
                let title = self.charts.title_input.read(cx).value().trim().to_owned();
                if !title.is_empty() {
                    parsed.title = title;
                }
                if let Ok(w) = self.charts.width_input.read(cx).value().trim().parse::<u32>() {
                    parsed.width_px = w.clamp(240, 4096);
                }
                if let Ok(h) = self.charts.height_input.read(cx).value().trim().parse::<u32>() {
                    parsed.height_px = h.clamp(180, 4096);
                }
                self.charts.spec = parsed;
                self.sync_chart_inputs_from_spec(window, cx);
                self.render_chart_preview(cx);
            }
            Err(err) => {
                self.charts.error = Some(err);
                cx.notify();
            }
        }
    }

    pub(super) fn save_chart_to_assets(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        let raw_name = self.charts.filename_input.read(cx).value().trim().to_owned();
        let stem = sanitize_diagram_stem(&raw_name);
        let Ok(spec_json) = self.charts.spec.to_pretty_json() else {
            return;
        };
        let img_ext = self.charts.output_format.slug();
        let img_res = match self.charts.output_format {
            ChartOutputFormat::Svg => render_chart_svg(&self.charts.spec).map(String::into_bytes),
            ChartOutputFormat::Png => render_chart_png(&self.charts.spec, self.charts.export_scale),
        };
        let bytes = match img_res {
            Ok(b) => b,
            Err(err) => {
                self.charts.error = Some(err);
                cx.notify();
                return;
            }
        };
        match save_chart_bundle(ws.root(), &stem, &spec_json, img_ext, &bytes) {
            Ok(entry) => {
                let rel = entry.primary_rel.to_string_lossy().into_owned();
                self.charts.status_note = Some(
                    self.t(&LocalizedMessage::new(keys::IDE_CHARTS_SAVED_NOTE).with_arg("path", rel))
                        .to_string(),
                );
                self.charts.error = None;
                self.sync_explorer_tree(cx);
                self.refresh_assets_catalog_if_open();
            }
            Err(err) => {
                self.charts.error = Some(format!("Failed saving chart: {err}"));
            }
        }
        cx.notify();
    }

    pub(super) fn download_chart_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw_name = self.charts.filename_input.read(cx).value().trim().to_owned();
        let stem = sanitize_diagram_stem(&raw_name);
        let ext = self.charts.output_format.slug();
        let default_name = format!("{stem}.{ext}");
        let start_dir = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .or_else(dirs::download_dir)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let img_res = match self.charts.output_format {
            ChartOutputFormat::Svg => render_chart_svg(&self.charts.spec).map(String::into_bytes),
            ChartOutputFormat::Png => render_chart_png(&self.charts.spec, self.charts.export_scale),
        };
        let bytes = match img_res {
            Ok(b) => b,
            Err(err) => {
                self.charts.error = Some(err);
                cx.notify();
                return;
            }
        };
        let receiver = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(dest))) = receiver.await else {
                return;
            };
            let res = write_file_bytes(&dest, &bytes).map_err(|e| e.to_string());
            let _ = this.update(cx, |shell, cx| {
                match res {
                    Ok(()) => {
                        shell.charts.status_note = Some(
                            shell
                                .t(&LocalizedMessage::new(keys::IDE_CHARTS_SAVED_NOTE)
                                    .with_arg("path", dest.display().to_string()))
                                .to_string(),
                        );
                        shell.charts.error = None;
                    }
                    Err(err) => shell.charts.error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn load_chart_bundle(
        &mut self,
        entry: ChartBundleEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(spec_path) = entry.spec_path.as_ref()
            && let Some(raw) = read_file_text(spec_path)
            && let Ok(spec) = ChartSpec::from_json(&raw)
        {
            self.charts.spec = spec;
            self.charts.filename_input.update(cx, |st, cx| {
                st.set_value(&entry.name, window, cx);
            });
            self.sync_chart_inputs_from_spec(window, cx);
            self.charts.right_tab = ChartsRightTab::Preview;
            self.render_chart_preview(cx);
        }
    }

    pub(super) fn delete_chart_bundle_action(
        &mut self,
        entry: ChartBundleEntry,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.as_ref() else {
            return;
        };
        if let Err(err) = delete_chart_bundle(ws.root(), &entry) {
            self.charts.error = Some(format!("Failed deleting chart: {err}"));
        } else {
            self.charts.error = None;
            self.sync_explorer_tree(cx);
            self.refresh_assets_catalog_if_open();
        }
        cx.notify();
    }
}
