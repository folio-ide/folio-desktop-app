//! Diagrams Studio powered by native Rust renderers (`merman` for Mermaid and `plantuml-core` for `PlantUML`).

mod actions;
mod gallery;
mod render;
mod svg;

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
