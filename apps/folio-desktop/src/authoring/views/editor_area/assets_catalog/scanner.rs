use super::AssetCatalogItem;
use crate::shell::FolioShell;
use gpui_kit::gpui::{Context, RenderImage};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_ASSET_THUMBS: usize = 512;
const MAX_BATCH_THUMB_DECODES: usize = 12;
const THUMB_MAX_W: u32 = 200;
const THUMB_MAX_H: u32 = 140;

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

    pub(super) fn request_asset_thumbs(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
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
}
