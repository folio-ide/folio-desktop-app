//! Diagrams Studio powered by native Rust renderers (`merman` for Mermaid and `plantuml-core` for `PlantUML`).

mod actions;
mod gallery;
mod render;
pub(super) mod svg;

use crate::shell::FolioShell;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, Window, div, px};
use gpui_kit::base::StyledExt as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiagramKind {
    Mermaid,
    PlantUml,
}

impl DiagramKind {
    pub(crate) const ALL: [Self; 2] = [Self::Mermaid, Self::PlantUml];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Mermaid => "Mermaid",
            Self::PlantUml => "PlantUML",
        }
    }

    pub(crate) const fn sample_source(self) -> &'static str {
        match self {
            Self::Mermaid => "flowchart LR\n  A[Inicio] --> B[Proceso]\n  B --> C[Resultado]",
            Self::PlantUml => "@startuml\nAlice -> Bob: Solicitud\nBob --> Alice: Respuesta\n@enduml",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiagramsRightTab {
    Preview,
    Saved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiagramOutputFormat {
    Svg,
    Png,
}

impl DiagramOutputFormat {
    pub(crate) const fn slug(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png => "png",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Svg => "SVG",
            Self::Png => "PNG",
        }
    }
}


/// Cohesive state for the native Diagrams Studio view.
pub(crate) struct DiagramsStudioState {
    pub open: bool,
    pub engine: DiagramKind,
    pub output_format: DiagramOutputFormat,
    pub source_input: gpui_kit::gpui::Entity<gpui_kit::component::input::EditorState>,
    pub filename_input: gpui_kit::gpui::Entity<gpui_kit::component::input::InputState>,
    pub preview_path: Option<std::path::PathBuf>,
    pub preview_dims: Option<(f32, f32)>,
    pub preview_bytes: Option<Vec<u8>>,
    pub zoom_pct: u16,
    pub right_tab: DiagramsRightTab,
    pub saved_preview_path: Option<std::path::PathBuf>,
    pub saved_preview_dims: Option<(f32, f32)>,
    pub saved_zoom_pct: u16,
    pub rendering: bool,
    pub error: Option<String>,
    pub status_note: Option<String>,
}

impl DiagramsStudioState {
    pub(crate) fn new(
        source_input: gpui_kit::gpui::Entity<gpui_kit::component::input::EditorState>,
        filename_input: gpui_kit::gpui::Entity<gpui_kit::component::input::InputState>,
    ) -> Self {
        Self {
            open: false,
            engine: DiagramKind::Mermaid,
            output_format: DiagramOutputFormat::Svg,
            source_input,
            filename_input,
            preview_path: None,
            preview_dims: None,
            preview_bytes: None,
            zoom_pct: 100,
            right_tab: DiagramsRightTab::Preview,
            saved_preview_path: None,
            saved_preview_dims: None,
            saved_zoom_pct: 100,
            rendering: false,
            error: None,
            status_note: None,
        }
    }
}

impl FolioShell {
    pub(in crate::authoring::views) fn render_diagrams_studio(
        &self,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let header = self.render_diagrams_header(cx);
        let left_pane = self.render_diagrams_editor_pane(cx);
        let right_pane = self.render_diagrams_preview_pane(cx);

        let split = h_resizable("diagrams-studio-split")
            .child(
                resizable_panel()
                    .size(px(460.0))
                    .size_range(px(280.0)..px(820.0))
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
