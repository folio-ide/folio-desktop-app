//! Full-page New Project view inside Home using GPUI Kit components (Typst & Pandoc only).

mod form;
mod preview_tree;

pub use preview_tree::{build_new_project_preview_items, render_project_structure_tree_box};

use std::path::Path;
use std::rc::Rc;

use folio_authoring::workspace::{
    DocumentLanguage, ProjectArchitecture, ProjectLayout, StylePreset,
};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tree::TreeState;
use gpui_kit::gpui::{
    App, ClickEvent, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};

/// Callback invoked when the user switches project architecture (`Typst`, `Dual`, `Hybrid`).
pub type ProjectArchCb = Box<dyn Fn(ProjectArchitecture, &mut Window, &mut App) + 'static>;
/// Callback invoked when the user picks a style preset (`StylePreset::id`).
pub type StylePresetCb = Box<dyn Fn(String, &mut Window, &mut App) + 'static>;
/// Callback invoked when the user switches document language (`es` / `en`).
pub type DocumentLangCb = Box<dyn Fn(DocumentLanguage, &mut Window, &mut App) + 'static>;
/// Callback invoked when the user switches folder layout (`Academic` / `Simple`).
pub type ProjectLayoutCb = Box<dyn Fn(ProjectLayout, &mut Window, &mut App) + 'static>;

/// Localized labels for the New Project page.
pub struct NewProjectLabels {
    /// Page title.
    pub title: SharedString,
    /// Page subtitle.
    pub subtitle: SharedString,
    /// Project name label.
    pub name_label: SharedString,
    /// Parent directory label.
    pub location_label: SharedString,
    /// Browse folder button label.
    pub browse_label: SharedString,
    /// Format section label.
    pub format_label: SharedString,
    /// Style pack section label.
    pub style_pack_label: SharedString,
    /// Language section label.
    pub language_label: SharedString,
    /// Structure section label.
    pub structure_label: SharedString,
    /// Structure preview section label.
    pub preview_label: SharedString,
    /// Preview footer hint.
    pub preview_hint: SharedString,
    /// Initialize Git repository toggle label.
    pub init_git_label: SharedString,
    /// Initialize Git repository description.
    pub git_desc: SharedString,
    /// Create button label.
    pub create_label: SharedString,
    /// Cancel button label.
    pub cancel_label: SharedString,
    /// Architecture title: Hybrid (`Pandoc + Typst`).
    pub arch_hybrid_title: SharedString,
    /// Architecture description: Hybrid.
    pub arch_hybrid_desc: SharedString,
    /// Architecture title: Native Typst.
    pub arch_native_title: SharedString,
    /// Architecture description: Native Typst.
    pub arch_native_desc: SharedString,
    /// Architecture title: Dual.
    pub arch_dual_title: SharedString,
    /// Architecture description: Dual.
    pub arch_dual_desc: SharedString,
    /// Layout description: Academic.
    pub layout_academic_desc: SharedString,
    /// Layout description: Simple.
    pub layout_simple_desc: SharedString,
}

/// Localized descriptions for the New Project structure preview tree.
pub struct NewProjectPreviewLabels {
    /// `front-matter/` description.
    pub front_matter: SharedString,
    /// Cover page file description.
    pub cover_page: SharedString,
    /// `content/` (academic) description.
    pub chapters_per_file: SharedString,
    /// Intro chapter description.
    pub intro: SharedString,
    /// Methods chapter description.
    pub methods: SharedString,
    /// `content/` (simple) description.
    pub markdown_doc: SharedString,
    /// Main document description.
    pub main_doc: SharedString,
    /// `templates/` description.
    pub centralized_styling: SharedString,
    /// `style.typ` description.
    pub typst_styles: SharedString,
    /// `assets/` description.
    pub images_diagrams: SharedString,
    /// `references.bib` description.
    pub bibliography: SharedString,
    /// `.folio/config.toml` description.
    pub project_settings: SharedString,
    /// `chapters/` (native) description.
    pub typst_chapters: SharedString,
    /// `markdown/` (dual) description.
    pub markdown_content: SharedString,
    /// `markdown/index.md` description.
    pub markdown_entry: SharedString,
    /// `typst/` (dual) description.
    pub print_edition: SharedString,
    /// `typst/main.typ` description.
    pub typst_entry: SharedString,
    /// `assets/` (dual) description.
    pub shared_assets: SharedString,
}

/// Callbacks wired from `FolioShell` into the New Project page.
pub struct NewProjectActions<B, Cr, Cl, K, G> {
    /// Selects project architecture (`Typst`, `Pandoc + Typst`, `Dual`).
    pub select_architecture: ProjectArchCb,
    /// Selects a style preset (`StylePreset::id`).
    pub select_preset: StylePresetCb,
    /// Selects document language (`es` / `en`).
    pub select_language: DocumentLangCb,
    /// Selects folder layout (`Academic` / `Simple`).
    pub select_layout: ProjectLayoutCb,
    /// Opens native directory chooser for parent location.
    pub browse: B,
    /// Creates the project and switches to Chat.
    pub create: Cr,
    /// Cancels and returns to Projects.
    pub close: Cl,
    /// Handles Escape / Enter key presses.
    pub key_down: K,
    /// Toggles `git init` after scaffolding.
    pub toggle_git: G,
}

/// Snapshot of state needed for rendering the New Project page.
pub struct NewProjectViewState<'a> {
    /// Project name text input entity.
    pub name_input: &'a Entity<InputState>,
    /// Current typed project name.
    pub name_value: &'a str,
    /// Destination parent directory.
    pub parent_dir: &'a Path,
    /// Selected project architecture (`Native`, `Dual`, `Hybrid`).
    pub architecture: ProjectArchitecture,
    /// Available Style Packs discovered from `~/.folio/styles`.
    pub style_packs: &'a [StylePreset],
    /// Selected style preset ID.
    pub selected_preset_id: &'a str,
    /// Selected primary document language (`es`, `en`).
    pub language: DocumentLanguage,
    /// Selected folder layout (`Academic`, `Simple`).
    pub layout: ProjectLayout,
    /// Whether `git init` will run after scaffolding.
    pub init_git: bool,
    /// GPUI Kit [`TreeState`] for the structure preview.
    pub preview_tree: &'a Entity<TreeState>,
    /// Optional validation/creation error shown inline.
    pub error: Option<&'a str>,
}

/// Renders the full-page 2-column New Project view inside Home (Typst & Pandoc only).
pub fn render_new_project_page<B, Cr, Cl, K, G>(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    actions: NewProjectActions<B, Cr, Cl, K, G>,
    max_w: f32,
    cx: &App,
) -> impl IntoElement
where
    B: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Cr: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Cl: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    K: Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    G: Fn(&bool, &mut Window, &mut App) + 'static,
{
    let on_close = Rc::new(actions.close);
    let left_col = form::render_left_form(
        state,
        labels,
        actions.browse,
        actions.select_architecture,
        actions.select_preset,
        actions.select_language,
        actions.select_layout,
        actions.toggle_git,
        actions.create,
        on_close,
        cx,
    );
    let right_col = preview_tree::render_structure_preview_column(state, labels, cx);

    div()
        .id("home-new-project-page")
        .w_full()
        .max_w(px(max_w))
        .h_full()
        .min_h_0()
        .overflow_y_scrollbar()
        .on_key_down(actions.key_down)
        .h_flex()
        .items_start()
        .gap_8()
        .child(left_col)
        .child(right_col)
}
