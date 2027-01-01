//! Recursive Assets Catalog view for `assets/` (virtualized grid + downscaled LRU thumbnails).

mod import;
mod render;
mod scanner;

pub(crate) use folio_authoring::workspace::{AssetCatalogItem, scan_workspace_assets};
use folio_authoring::workspace::compute_asset_usages;

use std::path::PathBuf;
use std::sync::Arc;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, ExternalPaths, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div, uniform_list,
};

use crate::shell::FolioShell;

pub(super) const CARD_WIDTH: f32 = 210.0;
pub(super) const CARD_GAP: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetsFormatFilter {
    All,
    Raster,
    Vector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetsUsageFilter {
    All,
    InUse,
    Unused,
}

/// State for the recursive workspace `assets/` catalog view.
pub(crate) struct AssetsCatalogState {
    pub(crate) open: bool,
    pub(crate) format_filter: AssetsFormatFilter,
    pub(crate) usage_filter: AssetsUsageFilter,
    pub(crate) filter_input: gpui_kit::gpui::Entity<gpui_kit::component::input::InputState>,
    pub(crate) filter: String,
    pub(crate) _filter_sub: gpui_kit::gpui::Subscription,
    pub(crate) items: Vec<AssetCatalogItem>,
    pub(crate) usages_cache: Arc<std::collections::HashMap<String, Vec<String>>>,
    pub(crate) thumb_cache: std::collections::HashMap<PathBuf, Arc<gpui_kit::gpui::RenderImage>>,
    pub(crate) thumb_lru: std::collections::VecDeque<PathBuf>,
    pub(crate) thumb_loading: std::collections::BTreeSet<PathBuf>,
    pub(crate) thumb_failed: std::collections::BTreeSet<PathBuf>,
    pub(crate) image_cache: gpui_kit::gpui::Entity<gpui_kit::gpui::RetainAllImageCache>,
    pub(crate) lightbox_view:
        Option<gpui_kit::gpui::Entity<crate::authoring::views::panes::image_lightbox::ImageLightboxView>>,
    pub(crate) scroll: gpui_kit::gpui::UniformListScrollHandle,
}

impl AssetsCatalogState {
    pub(crate) fn new(
        filter_input: gpui_kit::gpui::Entity<gpui_kit::component::input::InputState>,
        filter_sub: gpui_kit::gpui::Subscription,
        cx: &mut gpui_kit::gpui::App,
    ) -> Self {
        Self {
            open: false,
            format_filter: AssetsFormatFilter::All,
            usage_filter: AssetsUsageFilter::All,
            filter_input,
            filter: String::new(),
            _filter_sub: filter_sub,
            items: Vec::new(),
            usages_cache: Arc::new(std::collections::HashMap::new()),
            thumb_cache: std::collections::HashMap::new(),
            thumb_lru: std::collections::VecDeque::new(),
            thumb_loading: std::collections::BTreeSet::new(),
            thumb_failed: std::collections::BTreeSet::new(),
            image_cache: gpui_kit::gpui::RetainAllImageCache::new(cx),
            lightbox_view: None,
            scroll: gpui_kit::gpui::UniformListScrollHandle::new(),
        }
    }
}

impl FolioShell {
    /// Opens the recursive `assets/` image catalog view.
    pub(crate) fn open_assets_catalog(&mut self, cx: &mut Context<Self>) {
        if let Some(ws) = self.workspace.as_ref() {
            self.assets_catalog.items = scan_workspace_assets(ws.root());
        } else {
            self.assets_catalog.items.clear();
        }
        self.assets_catalog.thumb_cache.clear();
        self.assets_catalog.thumb_lru.clear();
        self.assets_catalog.thumb_loading.clear();
        self.assets_catalog.thumb_failed.clear();
        self.assets_catalog.open = true;
        self.bibliography.open = false;
        self.project_settings_open = false;
        self.diagrams.open = false;
        self.charts.open = false;
        self.doc_viewer.open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        self.refresh_assets_usages_async(cx);
        self.refresh_ide_project_counts_async(cx);
        cx.notify();
    }

    pub(crate) fn refresh_assets_catalog_if_open(&mut self) {
        if self.assets_catalog.open
            && let Some(ws) = self.workspace.as_ref()
        {
            self.assets_catalog.items = scan_workspace_assets(ws.root());
            self.assets_catalog.thumb_cache.clear();
            self.assets_catalog.thumb_lru.clear();
            self.assets_catalog.thumb_loading.clear();
            self.assets_catalog.thumb_failed.clear();
        }
    }

    fn compute_assets_columns(&self, window: &Window) -> usize {
        let viewport_w = f32::from(window.viewport_size().width);
        let sidebar_w = if self.sidebar_open { 236.0 } else { 0.0 };
        let agent_w = if self.agent_panel.open { 360.0 } else { 0.0 };
        let avail_w = (viewport_w - sidebar_w - agent_w - 40.0).max(CARD_WIDTH);
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            ((avail_w + CARD_GAP) / (CARD_WIDTH + CARD_GAP))
                .floor()
                .max(1.0) as usize
        }
    }

    #[expect(clippy::too_many_lines)]
    pub(in crate::authoring::views) fn render_assets_catalog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let usages = &self.assets_catalog.usages_cache;
        let mut all_usage_count = 0usize;
        let mut in_use_count = 0usize;
        let query = self.assets_catalog.filter.trim().to_lowercase();
        let mut filtered: Vec<AssetCatalogItem> = Vec::new();
        for item in &self.assets_catalog.items {
            let matches_format = match self.assets_catalog.format_filter {
                AssetsFormatFilter::All => true,
                AssetsFormatFilter::Raster => !item.is_vector,
                AssetsFormatFilter::Vector => item.is_vector,
            };
            if !matches_format {
                continue;
            }
            let is_used = usages.get(&item.rel_path).is_some_and(|u| !u.is_empty());
            all_usage_count += 1;
            if is_used {
                in_use_count += 1;
            }
            let matches_usage = match self.assets_catalog.usage_filter {
                AssetsUsageFilter::All => true,
                AssetsUsageFilter::InUse => is_used,
                AssetsUsageFilter::Unused => !is_used,
            };
            if !matches_usage {
                continue;
            }
            let matches_query = query.is_empty()
                || item.file_name.to_lowercase().contains(&query)
                || item.rel_path.to_lowercase().contains(&query)
                || item.format_badge.to_lowercase().contains(&query);
            if matches_query {
                filtered.push(item.clone());
            }
        }
        let unused_count = all_usage_count.saturating_sub(in_use_count);

        let header = self.render_assets_catalog_header(
            filtered.len(),
            all_usage_count,
            in_use_count,
            unused_count,
            cx,
        );
        let empty_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_EMPTY));
        let copy_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_COPY_PATH));
        let delete_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_DELETE_ACTION));
        let usages_arc = Arc::clone(&self.assets_catalog.usages_cache);

        let body: AnyElement = if filtered.is_empty() {
            div()
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(empty_lbl)
                .into_any_element()
        } else {
            let cols = self.compute_assets_columns(window);
            let row_count = filtered.len().div_ceil(cols);
            let items_arc = Arc::new(filtered);
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .image_cache(self.assets_catalog.image_cache.clone())
                .child(
                    uniform_list(
                        "assets-catalog-grid",
                        row_count,
                        cx.processor(move |this, range: std::ops::Range<usize>, _win, cx| {
                            let mut needed_thumbs = Vec::new();
                            if let (Some(first_row), Some(last_row)) =
                                (range.clone().next(), range.clone().last())
                            {
                                let start_ix = first_row.saturating_sub(2) * cols;
                                let end_ix = ((last_row + 5) * cols).min(items_arc.len());
                                for item in &items_arc[start_ix..end_ix] {
                                    if !item.is_vector {
                                        needed_thumbs.push(item.abs_path.clone());
                                    }
                                }
                            }
                            if !needed_thumbs.is_empty() {
                                this.request_asset_thumbs(&needed_thumbs, cx);
                            }

                            let mut rows = Vec::with_capacity(range.len());
                            for row_idx in range {
                                let start_ix = row_idx * cols;
                                let end_ix = (start_ix + cols).min(items_arc.len());
                                let mut row = div()
                                    .id(ElementId::Name(format!("assets-row-{row_idx}").into()))
                                    .w_full()
                                    .px_5()
                                    .py_2()
                                    .h_flex()
                                    .items_start()
                                    .gap_4();
                                for ix in start_ix..end_ix {
                                    let item = &items_arc[ix];
                                    let cached = this.assets_catalog.thumb_cache.get(&item.abs_path).cloned();
                                    let failed = this.assets_catalog.thumb_failed.contains(&item.abs_path);
                                    let item_usages = usages_arc
                                        .get(&item.rel_path)
                                        .cloned()
                                        .unwrap_or_default();
                                    row = row.child(this.render_asset_card(
                                        ix,
                                        item,
                                        item_usages,
                                        cached,
                                        failed,
                                        copy_lbl.clone(),
                                        delete_lbl.clone(),
                                        cx,
                                    ));
                                }
                                rows.push(row);
                            }
                            rows
                        }),
                    )
                    .track_scroll(&self.assets_catalog.scroll)
                    .size_full(),
                )
                .into_any_element()
        };

        div()
            .id("assets-catalog-drop-zone")
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, win, cx| {
                this.import_external_image_paths(paths.paths(), "assets", false, win, cx);
            }))
            .child(header)
            .child(body)
            .into_any_element()
    }

    pub(crate) fn refresh_assets_usages_async(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            self.assets_catalog.usages_cache = Arc::new(std::collections::HashMap::new());
            return;
        };
        let ws_root = ws.root().to_path_buf();
        let items: Vec<(String, String)> = self
            .assets_catalog.items
            .iter()
            .map(|a| (a.rel_path.clone(), a.file_name.clone()))
            .collect();
        let docs: Vec<(String, PathBuf, Option<String>)> = ws
            .entries()
            .map(|entry| {
                let text = ws.buffer(entry.id()).map(|b| b.text().to_owned());
                (
                    entry.id().as_str().to_owned(),
                    ws_root.join(entry.relative_path()),
                    text,
                )
            })
            .collect();

        cx.spawn(async move |this, cx| {
            let computed = cx
                .background_executor()
                .spawn(async move { compute_asset_usages(&items, &docs) })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.assets_catalog.usages_cache = Arc::new(computed);
                cx.notify();
            });
        })
        .detach();
    }
}
