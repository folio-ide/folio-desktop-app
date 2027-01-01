//! Presentation views for the Authoring bounded context.


mod assets_catalog;
mod bibliography_studio;
mod charts_studio;
mod diagrams_studio;
mod document_viewer;
mod pdf_studio_host;
mod project_settings;
mod vcs_studio;

pub(crate) use self::assets_catalog::{
    AssetsCatalogState, scan_workspace_assets,
};
pub(crate) use self::bibliography_studio::BibliographyState;
pub(crate) use self::charts_studio::ChartsStudioState;
pub(crate) use self::diagrams_studio::DiagramsStudioState;
pub(crate) use self::document_viewer::DocViewerState;
pub(crate) use self::project_settings::{
    IdeProjectCounts, ProjectFilesState, compare_by_part_and_name,
    describe_uncommitted_order_change,
};
use crate::authoring::pane_tree::PaneTab;
use crate::authoring::preview::render_preview_pane;
use crate::shell::FolioShell;
use folio_settings::config::PreviewModePreference;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::{StyledExt as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::gpui::{
    Context, FontWeight, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use std::path::Path;

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_editor_area(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.settings_open {
            return crate::shell::render::home::motion::section_fade_in(
                "ide-view-settings",
                self.render_settings_view(cx),
            );
        }
        if self.assets_catalog.open {
            return self.render_assets_catalog(window, cx);
        }
        if self.bibliography.open {
            return crate::shell::render::home::motion::section_fade_in(
                "ide-view-bibliography",
                self.render_bibliography_studio(window, cx),
            );
        }
        if self.project_settings_open {
            return self.render_project_settings(window, cx);
        }
        if self.diagrams.open {
            return self.render_diagrams_studio(window, cx);
        }
        if self.charts.open {
            return self.render_charts_studio(window, cx);
        }
        if self.doc_viewer.open {
            return self.render_document_viewer(window, cx);
        }
        if self.pdf_studio.open {
            return crate::shell::render::home::motion::section_fade_in(
                "ide-view-pdf-studio",
                self.render_pdf_studio_host(window, cx),
            );
        }
        if self.sidebar_mode == crate::shell::SidebarMode::SourceControl {
            return crate::shell::render::home::motion::section_fade_in(
                "ide-view-vcs-studio",
                self.render_vcs_studio(window, cx),
            );
        }
        if let Some(vcs_detail) = self.render_vcs_detail_if_active(cx) {
            return vcs_detail;
        }
        if self.git_graph_open {
            return self.render_full_git_graph_view(cx).into_any_element();
        }
        if self.git_charts_open {
            return self.render_full_git_charts_view(cx).into_any_element();
        }
        if self.workspace.is_none() {
            return self.render_empty_canvas(cx).into_any_element();
        }

        let Some(root) = self.pane_tree.root() else {
            let title = self.t(&LocalizedMessage::new(keys::EDITOR_NO_FILE_OPEN));
            let hint = self.t(&LocalizedMessage::new(keys::EDITOR_SELECT_FILE_HINT));
            return div()
                .size_full()
                .v_flex()
                .items_center()
                .justify_center()
                .gap_2()
                .bg(cx.theme().background)
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(hint),
                )
                .into_any_element();
        };

        let editor_pane = self.render_pane_node(root, window, cx);
        let focused_is_image = self
            .pane_tree
            .focused()
            .and_then(|id| self.pane_tree.active_tab_of(id))
            .is_some_and(PaneTab::is_image);

        if self.config.preview.mode == PreviewModePreference::FollowFocus
            && self.preview_open
            && !focused_is_image
        {
            let workspace_root = self.workspace.as_ref().map(|ws| ws.root().to_path_buf());
            let active_doc = self.active_doc();
            let doc_dir = self
                .workspace
                .as_ref()
                .zip(active_doc.as_ref())
                .and_then(|(ws, id)| ws.buffer(id))
                .and_then(|buf| buf.path().parent().map(Path::to_path_buf))
                .and_then(|rel| workspace_root.as_ref().map(|root| root.join(rel)));
            let image_ctx = self.build_preview_image_context(
                doc_dir,
                workspace_root,
                self.preview_scroll.clone(),
                cx,
            );
            let preview_pane = render_preview_pane(
                &self.preview,
                &image_ctx,
                self.t(&LocalizedMessage::new(keys::PREVIEW_TITLE)),
                self.t(&LocalizedMessage::new(keys::PREVIEW_COMPILING)),
                self.t(&LocalizedMessage::new(keys::PREVIEW_EMPTY)),
                self.t(&LocalizedMessage::new(keys::PREVIEW_UNSUPPORTED)),
                cx,
            );
            h_resizable("editor-preview-split")
                .child(resizable_panel().child(editor_pane))
                .child(
                    resizable_panel()
                        .size_range(px(260.0)..px(960.0))
                        .child(preview_pane),
                )
                .into_any_element()
        } else {
            editor_pane
        }
    }

}
