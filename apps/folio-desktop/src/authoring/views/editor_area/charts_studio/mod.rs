//! Dedicated Charts Studio view: visual plot catalog + 100% no-code graphical editor
//! with per-chart themes, visual data table, live preview, and SVG/PNG export.

mod actions;
mod catalog;
mod data_editor;
mod gallery;
mod inspector;
mod native_chart;

use crate::shell::FolioShell;
use folio_authoring::charts::{ChartKind, ChartOutputFormat, ChartSpec};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::InputState;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, IntoElement as _, ParentElement as _, Styled as _, Subscription,
    Window, div, px,
};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChartsViewMode {
    Catalog,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChartsRightTab {
    Preview,
    Saved,
}

/// Visual preset entry shown in the Charts Studio plot catalog.
#[derive(Debug, Clone)]
pub(crate) struct ChartCatalogPreset {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub kind: ChartKind,
    pub stacked: bool,
    pub horizontal: bool,
    pub donut: bool,
    pub smooth: bool,
    pub step: bool,
    pub pad_angle: f32,
    pub show_values: bool,
    pub show_grid: bool,
    pub fill_opacity: Option<f32>,
    pub sample_variant: u8,
}

/// Cohesive state for the Charts Studio view (100% graphical, zero raw JSON required).
pub(crate) struct ChartsStudioState {
    pub open: bool,
    pub view_mode: ChartsViewMode,
    pub spec: ChartSpec,
    pub output_format: ChartOutputFormat,
    pub export_scale: f32,
    pub filename_input: Entity<InputState>,
    pub title_input: Entity<InputState>,
    pub subtitle_input: Entity<InputState>,
    pub x_label_input: Entity<InputState>,
    pub y_label_input: Entity<InputState>,
    pub width_input: Entity<InputState>,
    pub height_input: Entity<InputState>,
    pub _meta_subs: Vec<Subscription>,
    pub syncing_inputs: bool,
    pub category_inputs: Vec<Entity<InputState>>,
    pub series_name_inputs: Vec<Entity<InputState>>,
    pub series_value_inputs: Vec<Vec<Entity<InputState>>>,
    pub candle_inputs: Vec<[Entity<InputState>; 5]>,
    pub sankey_inputs: Vec<[Entity<InputState>; 3]>,
    pub _data_subs: Vec<Subscription>,
    pub catalog_thumbs: Vec<(ChartCatalogPreset, PathBuf)>,
    pub catalog_filter: Option<ChartKind>,
    pub preview_path: Option<PathBuf>,
    pub preview_bytes: Option<Vec<u8>>,
    pub zoom_pct: u16,
    pub right_tab: ChartsRightTab,
    pub error: Option<String>,
    pub status_note: Option<String>,
}

impl ChartsStudioState {
    pub(crate) fn new(
        filename_input: Entity<InputState>,
        title_input: Entity<InputState>,
        subtitle_input: Entity<InputState>,
        x_label_input: Entity<InputState>,
        y_label_input: Entity<InputState>,
        width_input: Entity<InputState>,
        height_input: Entity<InputState>,
        meta_subs: Vec<Subscription>,
    ) -> Self {
        Self {
            open: false,
            view_mode: ChartsViewMode::Catalog,
            spec: ChartSpec::default(),
            output_format: ChartOutputFormat::Svg,
            export_scale: 2.0,
            filename_input,
            title_input,
            subtitle_input,
            x_label_input,
            y_label_input,
            width_input,
            height_input,
            _meta_subs: meta_subs,
            syncing_inputs: false,
            category_inputs: Vec::new(),
            series_name_inputs: Vec::new(),
            series_value_inputs: Vec::new(),
            candle_inputs: Vec::new(),
            sankey_inputs: Vec::new(),
            _data_subs: Vec::new(),
            catalog_thumbs: Vec::new(),
            catalog_filter: None,
            preview_path: None,
            preview_bytes: None,
            zoom_pct: 100,
            right_tab: ChartsRightTab::Preview,
            error: None,
            status_note: None,
        }
    }
}

impl FolioShell {
    pub(in crate::authoring::views) fn render_charts_studio(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.charts.view_mode == ChartsViewMode::Catalog {
            return self.render_charts_catalog_view(window, cx);
        }

        let header = self.render_charts_header(cx);
        let left_pane = self.render_charts_inspector_pane(cx);
        let right_pane = self.render_charts_preview_pane(cx);

        let split = h_resizable("charts-studio-split")
            .child(
                resizable_panel()
                    .size(px(500.0))
                    .size_range(px(340.0)..px(820.0))
                    .child(left_pane),
            )
            .child(resizable_panel().child(right_pane));

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(split))
            .into_any_element()
    }
}
