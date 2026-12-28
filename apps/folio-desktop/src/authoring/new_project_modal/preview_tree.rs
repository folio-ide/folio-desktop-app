use super::{NewProjectLabels, NewProjectPreviewLabels, NewProjectViewState};
use folio_authoring::workspace::{ProjectArchitecture, ProjectLayout};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::{TreeItem, TreeState, tree};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    App, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};

/// Builds `gpui_kit` [`TreeItem`]s for the New Project structure preview.
#[must_use]
pub fn build_new_project_preview_items(
    arch: ProjectArchitecture,
    layout: ProjectLayout,
    labels: &NewProjectPreviewLabels,
) -> Vec<TreeItem> {
    match arch {
        ProjectArchitecture::Hybrid => build_hybrid_preview_items(layout, labels),
        ProjectArchitecture::Native => build_native_preview_items(layout, labels),
        ProjectArchitecture::Dual => build_dual_preview_items(labels),
    }
}

fn tree_dir(id: &str, label: &str, children: Vec<TreeItem>) -> TreeItem {
    TreeItem::new(id.to_owned(), label.to_owned())
        .folder(true)
        .expanded(true)
        .children(children)
}

fn tree_file(id: &str, label: &str) -> TreeItem {
    TreeItem::new(id.to_owned(), label.to_owned())
}

fn build_hybrid_preview_items(layout: ProjectLayout, l: &NewProjectPreviewLabels) -> Vec<TreeItem> {
    let mut items = Vec::new();
    if layout == ProjectLayout::Academic {
        items.push(tree_dir(
            &format!("front-matter|{}", l.front_matter),
            "front-matter",
            vec![tree_file(&format!("01-cover.md|{}", l.cover_page), "01-cover.md")],
        ));
        items.push(tree_dir(
            &format!("chapters|{}", l.chapters_per_file),
            "chapters",
            vec![tree_file(
                &format!("10-introduction.md|{}", l.intro),
                "10-introduction.md",
            )],
        ));
        items.push(tree_dir(
            "back-matter|Back matter",
            "back-matter",
            vec![tree_file("90-conclusions.md", "90-conclusions.md")],
        ));
    } else {
        items.push(tree_dir(
            &format!("content|{}", l.markdown_doc),
            "content",
            vec![tree_file(&format!("01-document.md|{}", l.main_doc), "01-document.md")],
        ));
    }
    items.push(tree_dir(
        &format!("templates|{}", l.centralized_styling),
        "templates",
        vec![tree_file(&format!("style.typ|{}", l.typst_styles), "style.typ")],
    ));
    items.push(tree_dir(
        &format!("assets|{}", l.images_diagrams),
        "assets",
        vec![
            tree_dir("assets/images", "images", vec![]),
            tree_dir("assets/diagrams", "diagrams", vec![]),
        ],
    ));
    items.push(tree_dir(
        &format!(".folio|{}", l.project_settings),
        ".folio",
        vec![
            tree_file(".folio/config.toml", "config.toml"),
            tree_file(".folio/pdf.toml", "pdf.toml"),
        ],
    ));
    items.push(tree_file(
        &format!("references.bib|{}", l.bibliography),
        "references.bib",
    ));
    items.push(tree_file("README.md", "README.md"));
    items
}

fn build_native_preview_items(layout: ProjectLayout, l: &NewProjectPreviewLabels) -> Vec<TreeItem> {
    let mut items = Vec::new();
    if layout == ProjectLayout::Academic {
        items.push(tree_dir(
            &format!("chapters/|{}", l.typst_chapters),
            "chapters",
            vec![
                tree_file(&format!("01-intro.typ|{}", l.intro), "01-intro.typ"),
                tree_file(&format!("02-methods.typ|{}", l.methods), "02-methods.typ"),
            ],
        ));
    }
    items.push(tree_dir(
        &format!("templates/|{}", l.centralized_styling),
        "templates",
        vec![tree_file(&format!("style.typ|{}", l.typst_styles), "style.typ")],
    ));
    items.push(tree_dir(
        &format!("assets/|{}", l.images_diagrams),
        "assets",
        vec![
            tree_dir("assets/images/", "images", vec![]),
            tree_dir("assets/diagrams/", "diagrams", vec![]),
        ],
    ));
    if layout == ProjectLayout::Academic {
        items.push(tree_file(
            &format!("references.bib|{}", l.bibliography),
            "references.bib",
        ));
    }
    items.push(tree_file(&format!("main.typ|{}", l.main_doc), "main.typ"));
    items.push(tree_file(
        &format!(".folio/config.toml|{}", l.project_settings),
        ".folio/config.toml",
    ));
    items
}

fn build_dual_preview_items(l: &NewProjectPreviewLabels) -> Vec<TreeItem> {
    vec![
        tree_dir(
            &format!("markdown/|{}", l.markdown_content),
            "markdown",
            vec![tree_file(
                &format!("index.md|{}", l.markdown_entry),
                "index.md",
            )],
        ),
        tree_dir(
            &format!("typst/|{}", l.print_edition),
            "typst",
            vec![
                tree_file(
                    &format!("templates/style.typ|{}", l.centralized_styling),
                    "templates/style.typ",
                ),
                tree_file(&format!("main.typ|{}", l.typst_entry), "main.typ"),
            ],
        ),
        tree_dir(
            &format!("assets/|{}", l.shared_assets),
            "assets",
            vec![
                tree_dir("assets/images/", "images", vec![]),
                tree_dir("assets/diagrams/", "diagrams", vec![]),
            ],
        ),
        tree_file(
            &format!(".folio/config.toml|{}", l.project_settings),
            ".folio/config.toml",
        ),
    ]
}

pub(super) fn render_structure_preview_column(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(300.0))
        .pt_8()
        .child(render_project_structure_tree_box(
            state.preview_tree,
            "new-proj-tree-row",
            labels.preview_label.clone(),
            labels.preview_hint.clone(),
            cx,
        ))
}

/// Renders the shared `gpui-kit` `Tree` structure preview card used by New Project and Document Proposal.
pub fn render_project_structure_tree_box(
    preview_tree: &Entity<TreeState>,
    id_prefix: &'static str,
    title: SharedString,
    hint: SharedString,
    cx: &App,
) -> impl IntoElement {
    let tree_el = tree(preview_tree, move |ix, entry, _selected, _win, cx| {
        let item = entry.item();
        let is_folder = entry.is_folder();
        let expanded = entry.is_expanded();
        let desc = item
            .id
            .as_ref()
            .split_once('|')
            .map_or("", |(_, d)| d)
            .to_owned();
        let chevron = if is_folder {
            Icon::new(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .xsmall()
            .text_color(cx.theme().muted_foreground)
            .into_any_element()
        } else {
            div().w(px(12.0)).into_any_element()
        };
        let icon = if is_folder {
            Icon::new(IconName::FolderOpen).xsmall()
        } else {
            Icon::new(LucideIcon::FileText).xsmall()
        };

        ListItem::new((id_prefix, ix))
            .py_1()
            .px_2()
            .rounded(cx.theme().radius)
            .child(
                div()
                    .w_full()
                    .pl(px(if entry.depth() == 0 { 0.0 } else { 16.0 }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(chevron)
                            .child(icon.text_color(cx.theme().muted_foreground))
                            .child(item.label.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(desc),
                    ),
            )
    });

    let tree_state = preview_tree.read(cx);
    let visible_rows = (0usize..)
        .take_while(|&ix| tree_state.entry(ix).is_some())
        .count();
    let tree_height = (visible_rows as f32 * 26.0 + 24.0).clamp(160.0, 520.0);

    div()
        .w_full()
        .v_flex()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .child(
            div()
                .w_full()
                .h(px(tree_height))
                .p_3()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.35))
                .child(tree_el),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(hint),
        )
}
