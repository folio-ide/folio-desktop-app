//! Dedicated Charts Studio view (`Bar`, `Line`, `Area`, `Pie`, `Radar`, `Candlestick`, `Sankey`)
//! with per-chart independent themes, editable JSON spec, live SVG preview, and SVG/PNG export.

mod actions;
mod gallery;
mod inspector;

use crate::shell::FolioShell;
use folio_authoring::charts::{ChartOutputFormat, ChartSpec};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{EditorState, InputState};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::gpui::{AnyElement, Context, Entity, IntoElement as _, ParentElement as _, Styled as _, Window, div, px};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChartsRightTab {
    Preview,
    Saved,
}

/// Cohesive state for the Charts Studio view.
pub(crate) struct ChartsStudioState {
    pub open: bool,
    pub spec: ChartSpec,
    pub output_format: ChartOutputFormat,
    pub export_scale: f32,
    pub json_input: Entity<EditorState>,
    pub filename_input: Entity<InputState>,
    pub title_input: Entity<InputState>,
    pub width_input: Entity<InputState>,
    pub height_input: Entity<InputState>,
    pub preview_path: Option<PathBuf>,
    pub preview_bytes: Option<Vec<u8>>,
    pub zoom_pct: u16,
    pub right_tab: ChartsRightTab,
    pub error: Option<String>,
    pub status_note: Option<String>,
}

impl ChartsStudioState {
    pub(crate) fn new(
        json_input: Entity<EditorState>,
        filename_input: Entity<InputState>,
        title_input: Entity<InputState>,
        width_input: Entity<InputState>,
        height_input: Entity<InputState>,
    ) -> Self {
        Self {
            open: false,
            spec: ChartSpec::default(),
            output_format: ChartOutputFormat::Svg,
            export_scale: 2.0,
            json_input,
            filename_input,
            title_input,
            width_input,
            height_input,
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
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let header = self.render_charts_header(cx);
        let left_pane = self.render_charts_inspector_pane(cx);
        let right_pane = self.render_charts_preview_pane(cx);

        let split = h_resizable("charts-studio-split")
            .child(
                resizable_panel()
                    .size(px(450.0))
                    .size_range(px(300.0)..px(760.0))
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
