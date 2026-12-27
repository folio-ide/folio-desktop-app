//! Recursive Assets Catalog view for `assets/` (virtualized grid + downscaled LRU thumbnails).

mod import;
mod render;
mod scanner;

pub(crate) use scanner::scan_workspace_assets;

use std::collections::HashMap;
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

#[derive(Debug, Clone)]
pub(crate) struct AssetCatalogItem {
    pub abs_path: PathBuf,
    pub rel_path: String,
    pub file_name: String,
    pub format_badge: String,
    pub is_vector: bool,
    pub dimensions: Option<(usize, usize)>,
    pub size_bytes: u64,
}

impl FolioShell {
    /// Opens the recursive `assets/` image catalog view.
    pub(crate) fn open_assets_catalog(&mut self, cx: &mut Context<Self>) {
        if let Some(ws) = self.workspace.as_ref() {
            self.assets_catalog_items = scan_workspace_assets(ws.root());
        } else {
            self.assets_catalog_items.clear();
        }
        self.assets_thumb_cache.clear();
        self.assets_thumb_lru.clear();
        self.assets_thumb_loading.clear();
        self.assets_thumb_failed.clear();
        self.assets_catalog_open = true;
        self.bibliography_studio_open = false;
        self.project_settings_open = false;
        self.diagrams_studio_open = false;
        self.doc_viewer_open = false;
        self.pdf_studio.open = false;
        self.settings_open = false;
        self.app_menu_open = false;
        self.active_diff = None;
        self.selected_commit = None;
        self.refresh_assets_usages_async(cx);
        cx.notify();
    }

    pub(crate) fn refresh_assets_catalog_if_open(&mut self) {
        if self.assets_catalog_open
            && let Some(ws) = self.workspace.as_ref()
        {
            self.assets_catalog_items = scan_workspace_assets(ws.root());
            self.assets_thumb_cache.clear();
            self.assets_thumb_lru.clear();
            self.assets_thumb_loading.clear();
            self.assets_thumb_failed.clear();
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
        let usages = &self.assets_usages_cache;
        let format_matched: Vec<AssetCatalogItem> = self
            .assets_catalog_items
            .iter()
            .filter(|item| match self.assets_format_filter {
                AssetsFormatFilter::All => true,
                AssetsFormatFilter::Raster => !item.is_vector,
                AssetsFormatFilter::Vector => item.is_vector,
            })
            .cloned()
            .collect();

        let all_usage_count = format_matched.len();
        let in_use_count = format_matched
            .iter()
            .filter(|it| usages.get(&it.rel_path).is_some_and(|u| !u.is_empty()))
            .count();
        let unused_count = all_usage_count.saturating_sub(in_use_count);

        let query = self.assets_filter.trim().to_lowercase();
        let filtered: Vec<AssetCatalogItem> = format_matched
            .into_iter()
            .filter(|item| {
                let is_used = usages.get(&item.rel_path).is_some_and(|u| !u.is_empty());
                match self.assets_usage_filter {
                    AssetsUsageFilter::All => true,
                    AssetsUsageFilter::InUse => is_used,
                    AssetsUsageFilter::Unused => !is_used,
                }
            })
            .filter(|item| {
                query.is_empty()
                    || item.file_name.to_lowercase().contains(&query)
                    || item.rel_path.to_lowercase().contains(&query)
                    || item.format_badge.to_lowercase().contains(&query)
            })
            .collect();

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
        let usages_arc = Arc::new(self.assets_usages_cache.clone());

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
                .image_cache(self.assets_image_cache.clone())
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
                                    let cached = this.assets_thumb_cache.get(&item.abs_path).cloned();
                                    let failed = this.assets_thumb_failed.contains(&item.abs_path);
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
                    .track_scroll(&self.assets_scroll)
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
            self.assets_usages_cache.clear();
            return;
        };
        let ws_root = ws.root().to_path_buf();
        let items: Vec<(String, String)> = self
            .assets_catalog_items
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
                .spawn(async move {
                    let mut map: HashMap<String, Vec<String>> =
                        items.iter().map(|(rel, _)| (rel.clone(), Vec::new())).collect();
                    let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
                    for (rel, fname) in &items {
                        by_name.entry(fname.as_str()).or_default().push(rel.as_str());
                    }

                    for (doc_rel, abs_path, buffered) in docs {
                        let text = buffered
                            .or_else(|| std::fs::read_to_string(&abs_path).ok())
                            .unwrap_or_default();
                        for (line_idx, line) in text.lines().enumerate() {
                            for (fname, rels) in &by_name {
                                if line.contains(fname) {
                                    for rel in rels {
                                        if line.contains(rel) || *fname == *rel || line.contains(fname) {
                                            map.entry((*rel).to_owned())
                                                .or_default()
                                                .push(format!("{doc_rel}:{}", line_idx + 1));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    map
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                shell.assets_usages_cache = computed;
                cx.notify();
            });
        })
        .detach();
    }
}
