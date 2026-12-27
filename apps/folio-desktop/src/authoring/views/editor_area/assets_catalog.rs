//! Recursive Assets Catalog view for `assets/` (virtualized grid + downscaled LRU thumbnails).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, ClipboardItem, Context, ElementId, ExternalPaths, FontWeight, ImageSource,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, RenderImage, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, px,
    uniform_list,
};

use crate::shell::FolioShell;

const MAX_ASSET_THUMBS: usize = 512;
const MAX_BATCH_THUMB_DECODES: usize = 12;
const THUMB_MAX_W: u32 = 200;
const THUMB_MAX_H: u32 = 140;
const CARD_WIDTH: f32 = 210.0;
const CARD_GAP: f32 = 16.0;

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

const SUPPORTED_IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "svg", "gif"];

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

/// Recursively scans `<root>/assets` (including all nested subdirectories) for images.
pub(crate) fn scan_workspace_assets(root: &Path) -> Vec<AssetCatalogItem> {
    let assets_dir = root.join("assets");
    if !assets_dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    collect_assets_recursive(root, &assets_dir, &mut out);
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    out
}

fn collect_assets_recursive(root: &Path, dir: &Path, out: &mut Vec<AssetCatalogItem>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_assets_recursive(root, &path, out);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let ext_lc = ext.to_ascii_lowercase();
        let is_supported = matches!(
            ext_lc.as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "gif"
                | "svg"
                | "avif"
                | "tiff"
                | "tif"
                | "bmp"
                | "ico"
        );
        if !is_supported {
            continue;
        }
        let rel_path = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = path.file_name().map_or_else(
            || rel_path.clone(),
            |n| n.to_string_lossy().into_owned(),
        );
        let size_bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
        let dimensions = imagesize::size(&path).ok().map(|d| (d.width, d.height));
        let format_badge = ext_lc.to_ascii_uppercase();
        let is_vector = ext_lc == "svg";

        out.push(AssetCatalogItem {
            abs_path: path,
            rel_path,
            file_name,
            format_badge,
            is_vector,
            dimensions,
            size_bytes,
        });
    }
}

fn decode_downscaled_thumbnail(path: &Path) -> Option<Arc<RenderImage>> {
    let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let decoded = reader.decode().ok()?;
    let thumb = if decoded.width() > THUMB_MAX_W || decoded.height() > THUMB_MAX_H {
        decoded.resize(THUMB_MAX_W, THUMB_MAX_H, image::imageops::FilterType::Triangle)
    } else {
        decoded
    };
    let mut bgra = thumb.to_rgba8();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(bgra)])))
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

    fn cache_asset_thumb(&mut self, path: PathBuf, image: Arc<RenderImage>) {
        self.assets_thumb_lru.retain(|p| p != &path);
        self.assets_thumb_lru.push_back(path.clone());
        self.assets_thumb_cache.insert(path, image);
        while self.assets_thumb_lru.len() > MAX_ASSET_THUMBS {
            if let Some(oldest) = self.assets_thumb_lru.pop_front() {
                self.assets_thumb_cache.remove(&oldest);
            }
        }
    }

    fn request_asset_thumbs(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.assets_thumb_loading.is_empty() {
            return;
        }
        let batch: Vec<PathBuf> = paths
            .iter()
            .filter(|p| {
                !self.assets_thumb_cache.contains_key(*p)
                    && !self.assets_thumb_loading.contains(*p)
                    && !self.assets_thumb_failed.contains(*p)
            })
            .take(MAX_BATCH_THUMB_DECODES)
            .cloned()
            .collect();
        if batch.is_empty() {
            return;
        }
        for path in &batch {
            self.assets_thumb_loading.insert(path.clone());
        }

        cx.spawn(async move |this, cx| {
            let decoded_batch: Vec<(PathBuf, Option<Arc<RenderImage>>)> = cx
                .background_executor()
                .spawn(async move {
                    std::thread::scope(|scope| {
                        #[expect(clippy::needless_collect)]
                        let handles: Vec<_> = batch
                            .into_iter()
                            .map(|path| {
                                scope.spawn(move || {
                                    let img = decode_downscaled_thumbnail(&path);
                                    (path, img)
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .filter_map(|h| h.join().ok())
                            .collect()
                    })
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                for (path_key, render_opt) in decoded_batch {
                    shell.assets_thumb_loading.remove(&path_key);
                    if !shell.assets_catalog_open {
                        continue;
                    }
                    if let Some(image) = render_opt {
                        shell.cache_asset_thumb(path_key, image);
                    } else {
                        shell.assets_thumb_failed.insert(path_key);
                    }
                }
                if shell.assets_catalog_open {
                    cx.notify();
                }
            });
        })
        .detach();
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
    pub(super) fn render_assets_catalog(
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

    fn render_assets_catalog_header(
        &self,
        count: usize,
        all_usage: usize,
        in_use_count: usize,
        unused_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let title = self.t(&LocalizedMessage::new(keys::IDE_NAV_ASSETS));
        let all_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_ALL));
        let raster_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_RASTER));
        let vector_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_VECTOR));
        let usage_all_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_ALL).with_arg("count", all_usage as i64),
        );
        let usage_used_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_IN_USE)
                .with_arg("count", in_use_count as i64),
        );
        let usage_unused_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_UNUSED)
                .with_arg("count", unused_count as i64),
        );
        let bring_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_IMPORT_BUTTON));
        let active_fmt_label = match self.assets_format_filter {
            AssetsFormatFilter::All => all_lbl.clone(),
            AssetsFormatFilter::Raster => raster_lbl.clone(),
            AssetsFormatFilter::Vector => vector_lbl.clone(),
        };
        let active_fmt = self.assets_format_filter;
        let shell_ent = cx.entity();

        div()
            .w_full()
            .px_5()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::Image)
                            .small()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(title),
                    )
                    .child(Tag::secondary().xsmall().child(count.to_string())),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ButtonGroup::new("assets-catalog-usage-group")
                            .outline()
                            .compact()
                            .multiple(false)
                            .child(
                                Button::new("assets-usage-all")
                                    .xsmall()
                                    .label(usage_all_lbl)
                                    .selected(self.assets_usage_filter == AssetsUsageFilter::All),
                            )
                            .child(
                                Button::new("assets-usage-in-use")
                                    .xsmall()
                                    .label(usage_used_lbl)
                                    .selected(
                                        self.assets_usage_filter == AssetsUsageFilter::InUse,
                                    ),
                            )
                            .child(
                                Button::new("assets-usage-unused")
                                    .xsmall()
                                    .label(usage_unused_lbl)
                                    .selected(
                                        self.assets_usage_filter == AssetsUsageFilter::Unused,
                                    ),
                            )
                            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                                if let Some(&idx) = selected.first() {
                                    this.assets_usage_filter = match idx {
                                        1 => AssetsUsageFilter::InUse,
                                        2 => AssetsUsageFilter::Unused,
                                        _ => AssetsUsageFilter::All,
                                    };
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Button::new("assets-format-filter-btn")
                            .outline()
                            .small()
                            .icon(LucideIcon::SlidersHorizontal)
                            .label(active_fmt_label)
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                let sh1 = shell_ent.clone();
                                let sh2 = shell_ent.clone();
                                let sh3 = shell_ent.clone();
                                menu.item(
                                    PopupMenuItem::new(all_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::All)
                                        .on_click(move |_, _, cx| {
                                            sh1.update(cx, |s, cx| {
                                                s.assets_format_filter = AssetsFormatFilter::All;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(raster_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::Raster)
                                        .on_click(move |_, _, cx| {
                                            sh2.update(cx, |s, cx| {
                                                s.assets_format_filter = AssetsFormatFilter::Raster;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(vector_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::Vector)
                                        .on_click(move |_, _, cx| {
                                            sh3.update(cx, |s, cx| {
                                                s.assets_format_filter = AssetsFormatFilter::Vector;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    )
                    .child(
                        div().w(px(190.0)).child(
                            Input::new(&self.assets_filter_input)
                                .small()
                                .prefix(Icon::new(LucideIcon::Search).xsmall()),
                        ),
                    )
                    .child(
                        Button::new("assets-bring-image")
                            .primary()
                            .small()
                            .icon(LucideIcon::Plus)
                            .label(bring_lbl)
                            .on_click(cx.listener(|this, _, win, cx| {
                                this.start_pick_and_import_image("assets", false, win, cx);
                            })),
                    ),
            )
    }

    #[expect(clippy::too_many_lines)]
    fn render_asset_card(
        &self,
        ix: usize,
        item: &AssetCatalogItem,
        usages: Vec<String>,
        cached_thumb: Option<Arc<RenderImage>>,
        decode_failed: bool,
        copy_lbl: SharedString,
        delete_lbl: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let abs_for_preview = item.abs_path.clone();
        let rel_for_copy = item.rel_path.clone();
        let item_for_del = item.clone();
        let usages_for_del = usages.clone();
        let dims_label = item
            .dimensions
            .map_or_else(|| "—".to_owned(), |(w, h)| format!("{w}×{h}"));
        let size_label = format_asset_size(item.size_bytes);
        let usage_badge = if usages.is_empty() {
            Tag::secondary()
                .xsmall()
                .child(self.t(&LocalizedMessage::new(keys::ASSETS_USAGE_BADGE_UNUSED)))
        } else {
            Tag::primary().xsmall().child(
                self.t(
                    &LocalizedMessage::new(keys::ASSETS_USAGE_BADGE_USED)
                        .with_arg("count", usages.len() as i64),
                ),
            )
        };

        let thumb_el: AnyElement = if item.is_vector {
            img(item.abs_path.clone())
                .max_w(px(192.0))
                .max_h(px(120.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if let Some(image) = cached_thumb {
            img(ImageSource::Render(image))
                .max_w(px(192.0))
                .max_h(px(120.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if decode_failed {
            Icon::new(LucideIcon::Image)
                .large()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        } else {
            div()
                .w(px(140.0))
                .h(px(88.0))
                .rounded(cx.theme().radius)
                .bg(cx.theme().skeleton.opacity(0.45))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(LucideIcon::Image)
                        .small()
                        .text_color(cx.theme().muted_foreground.opacity(0.6)),
                )
                .into_any_element()
        };

        div()
            .id(ElementId::Name(format!("asset-card-{ix}").into()))
            .w(px(CARD_WIDTH))
            .flex_shrink_0()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .overflow_hidden()
            .v_flex()
            .hover(|s| s.border_color(cx.theme().primary.opacity(0.6)))
            .child(
                div()
                    .id(ElementId::Name(format!("asset-thumb-{ix}").into()))
                    .w_full()
                    .h(px(136.0))
                    .bg(cx.theme().muted.opacity(0.55))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_2()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.image_viewer_zoom = 1.0;
                        this.image_viewer_pan = gpui_kit::gpui::Point::default();
                        this.preview_image_path = Some(abs_for_preview.clone());
                        cx.notify();
                    }))
                    .child(thumb_el),
            )
            .child(
                div()
                    .w_full()
                    .p_2p5()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(SharedString::from(item.file_name.clone())),
                            )
                            .child(Tag::secondary().xsmall().child(item.format_badge.clone())),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(SharedString::from(item.rel_path.clone())),
                            )
                            .child(usage_badge),
                    )
                    .child(
                        div()
                            .w_full()
                            .pt_0p5()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{dims_label} · {size_label}")),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(
                                        Button::new(("asset-copy-path", ix))
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::Copy)
                                            .tooltip(copy_lbl)
                                            .on_click(move |_, _, app| {
                                                app.write_to_clipboard(ClipboardItem::new_string(
                                                    rel_for_copy.clone(),
                                                ));
                                            }),
                                    )
                                    .child(
                                        Button::new(("asset-delete", ix))
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::Trash)
                                            .tooltip(delete_lbl)
                                            .on_click(cx.listener(move |this, _, win, cx| {
                                                this.request_delete_asset(
                                                    &item_for_del,
                                                    &usages_for_del,
                                                    win,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    ),
            )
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
                (entry.id().as_str().to_owned(), ws_root.join(entry.relative_path()), text)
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

    pub(crate) fn start_pick_and_import_image(
        &self,
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let target_dir = target_rel_dir.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |shell, win, cx| {
                shell.import_external_image_paths(
                    &paths,
                    &target_dir,
                    insert_into_active_editor,
                    win,
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn import_external_image_paths(
        &mut self,
        paths: &[PathBuf],
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let dest_dir = if target_rel_dir.is_empty() {
            ws_root.join("assets")
        } else {
            ws_root.join(target_rel_dir)
        };
        let _ = std::fs::create_dir_all(&dest_dir);

        for src_path in paths {
            let ext = src_path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            let file_name = src_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !SUPPORTED_IMAGE_EXTS.contains(&ext.as_str()) {
                let title = self.t(&LocalizedMessage::new(keys::ASSETS_IMPORT_UNSUPPORTED_TITLE));
                let detail = self.t(
                    &LocalizedMessage::new(keys::ASSETS_IMPORT_UNSUPPORTED_DETAIL)
                        .with_arg("file", file_name)
                        .with_arg("formats", SUPPORTED_IMAGE_EXTS.join(", ")),
                );
                window.push_notification(Notification::error(detail).title(title), cx);
                continue;
            }

            let dest_path = dest_dir.join(&file_name);
            if dest_path.exists() {
                self.open_image_conflict_dialog(
                    src_path.clone(),
                    dest_dir.clone(),
                    file_name,
                    target_rel_dir.to_owned(),
                    insert_into_active_editor,
                    window,
                    cx,
                );
            } else if std::fs::copy(src_path, &dest_path).is_ok() {
                self.finish_image_import(
                    &dest_path,
                    target_rel_dir,
                    insert_into_active_editor,
                    window,
                    cx,
                );
            }
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn open_image_conflict_dialog(
        &self,
        src_path: PathBuf,
        dest_dir: PathBuf,
        file_name: String,
        target_rel_dir: String,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_TITLE));
        let desc = self.t(
            &LocalizedMessage::new(keys::ASSETS_CONFLICT_DETAIL)
                .with_arg("file", file_name.clone())
                .with_arg(
                    "dest",
                    if target_rel_dir.is_empty() {
                        "assets".to_owned()
                    } else {
                        target_rel_dir.clone()
                    },
                ),
        );
        let replace_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_REPLACE));
        let keep_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_KEEP_BOTH));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh1 = shell_ent.clone();
            let sh2 = shell_ent.clone();
            let s1 = src_path.clone();
            let d1 = dest_dir.join(&file_name);
            let t1 = target_rel_dir.clone();
            let s2 = src_path.clone();
            let d2 = unique_dest_path(&dest_dir, &file_name);
            let t2 = target_rel_dir.clone();

            dialog
                .w(px(440.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("img-conflict-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("img-conflict-keep")
                                .outline()
                                .label(keep_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::copy(&s2, &d2).is_ok() {
                                        sh2.update(cx, |s, cx| {
                                            s.finish_image_import(
                                                &d2,
                                                &t2,
                                                insert_into_active_editor,
                                                win,
                                                cx,
                                            );
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("img-conflict-replace")
                                .primary()
                                .label(replace_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::copy(&s1, &d1).is_ok() {
                                        sh1.update(cx, |s, cx| {
                                            s.finish_image_import(
                                                &d1,
                                                &t1,
                                                insert_into_active_editor,
                                                win,
                                                cx,
                                            );
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn finish_image_import(
        &mut self,
        dest_path: &Path,
        target_rel_dir: &str,
        insert_into_active_editor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ws) = &self.workspace {
            self.assets_catalog_items = scan_workspace_assets(ws.root());
        }
        self.refresh_assets_usages_async(cx);
        let fname = dest_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dest_lbl = if target_rel_dir.is_empty() {
            "assets"
        } else {
            target_rel_dir
        };
        let msg = self.t(
            &LocalizedMessage::new(keys::ASSETS_IMPORT_ADDED_TOAST)
                .with_arg("file", fname.clone())
                .with_arg("dest", dest_lbl.to_owned()),
        );
        window.push_notification(Notification::success(msg), cx);

        if insert_into_active_editor
            && let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf())
            && let Ok(rel) = dest_path.strip_prefix(&ws_root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let doc_dir = self
                .active_doc()
                .and_then(|d| Path::new(d.as_str()).parent().map(Path::to_path_buf));
            let final_ref = if let Some(dir) = doc_dir.filter(|d| !d.as_os_str().is_empty()) {
                format!("{}{}", "../".repeat(dir.components().count()), rel_str)
            } else {
                rel_str
            };
            let snippet = format!("![{fname}]({final_ref})");
            if let Some(pid) = self.pane_tree.focused()
                && let Some(pe) = self.pane_editors.get(&pid)
            {
                pe.editor.update(cx, |st, cx| {
                    st.insert(&snippet, window, cx);
                });
            }
        }
        cx.notify();
    }

    fn request_delete_asset(
        &mut self,
        item: &AssetCatalogItem,
        usages: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if usages.is_empty() {
            if std::fs::remove_file(&item.abs_path).is_ok() {
                if let Some(ws) = &self.workspace {
                    self.assets_catalog_items = scan_workspace_assets(ws.root());
                }
                self.refresh_assets_usages_async(cx);
                cx.notify();
            }
            return;
        }

        let title = self.t(&LocalizedMessage::new(keys::ASSETS_DELETE_IN_USE_TITLE));
        let desc = self.t(
            &LocalizedMessage::new(keys::ASSETS_DELETE_IN_USE_DETAIL)
                .with_arg("file", item.rel_path.clone())
                .with_arg("places", usages.join(", ")),
        );
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_DELETE_CONFIRM));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let abs = item.abs_path.clone();
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let path = abs.clone();
            dialog
                .w(px(440.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("asset-del-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("asset-del-confirm")
                                .primary()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    if std::fs::remove_file(&path).is_ok() {
                                        sh.update(cx, |s, cx| {
                                            if let Some(ws) = &s.workspace {
                                                s.assets_catalog_items =
                                                    scan_workspace_assets(ws.root());
                                            }
                                            s.refresh_assets_usages_async(cx);
                                            cx.notify();
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }
}

fn unique_dest_path(dir: &Path, file_name: &str) -> PathBuf {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut n = 2usize;
    loop {
        let cand_name = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let cand = dir.join(cand_name);
        if !cand.exists() {
            return cand;
        }
        n += 1;
    }
}

fn format_asset_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        #[expect(clippy::cast_precision_loss)]
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{mb:.1} MB")
    }
}
