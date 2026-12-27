use super::super::super::super::*;
use crate::shell::render::home::snapshots;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::gpui::{AnyElement, Image, ImageFormat, ObjectFit, img};

impl FolioShell {
    pub(crate) fn update_active_project_snapshot(&mut self) {
        let Some(ws) = &self.workspace else {
            return;
        };
        let ws_root = ws.root().to_path_buf();
        let mut snap = self
            .project_snapshots
            .get(&ws_root)
            .cloned()
            .unwrap_or_else(|| snapshots::inspect_project_snapshot_from_disk(&ws_root));
        if let Some(doc) = self.active_doc() {
            snap.last_file = Some(doc.as_str().to_owned());
        }
        match &self.preview {
            crate::authoring::preview::PreviewContent::Pages(pages) if !pages.is_empty() => {
                snap.page_count = Some(pages.len());
            }
            crate::authoring::preview::PreviewContent::LazyPdf { page_count, .. } => {
                snap.page_count = Some(*page_count);
            }
            _ => {}
        }
        snap.diagnostics_count = self.diagnostics.len();
        snap.updated_epoch_secs = folio_agent::infrastructure::threads::now_epoch_secs();
        self.project_snapshots.upsert(&ws_root, snap);
    }

    pub(crate) fn ensure_latest_project_thumbnail(&mut self, cx: &mut Context<Self>) {
        let target = self
            .home_selected_project
            .clone()
            .or_else(|| self.config.general.recent_workspaces.first().cloned());
        if let Some(ws_path) = target {
            self.ensure_home_project_thumbnail(&ws_path, cx);
        }
        let recents = self.config.general.recent_workspaces.clone();
        for ws in recents {
            if self.project_snapshots.get(&ws).is_none() {
                let snap = snapshots::inspect_project_snapshot_from_disk(&ws);
                self.project_snapshots.upsert(&ws, snap);
            }
        }
    }

    pub(crate) fn ensure_home_project_thumbnail(
        &mut self,
        ws_path: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let needs_thumb = !self.home_project_thumbs.contains_key(ws_path)
            && !self.home_project_thumb_loading.contains(ws_path);
        let needs_snap = self.project_snapshots.get(ws_path).is_none();
        if !needs_thumb && !needs_snap {
            return;
        }
        let typst_bin = self
            .active_engine_binaries
            .get("typst")
            .and_then(|rw| rw.read().ok().and_then(|g| g.clone()))
            .unwrap_or_else(|| PathBuf::from("typst"));
        let ws_owned = ws_path.to_path_buf();
        if needs_thumb {
            self.home_project_thumb_loading.insert(ws_owned.clone());
        }

        cx.spawn(async move |this, cx| {
            let ws_bg = ws_owned.clone();
            let (thumb_res, snap_res) = std::thread::spawn(move || {
                let thumb = if needs_thumb {
                    render_project_thumbnail(&typst_bin, &ws_bg)
                } else {
                    None
                };
                let snap = if needs_snap {
                    Some(snapshots::inspect_project_snapshot_from_disk(&ws_bg))
                } else {
                    None
                };
                (thumb, snap)
            })
            .join()
            .unwrap_or((None, None));

            let _ = this.update(cx, |shell, cx| {
                if needs_thumb {
                    shell.home_project_thumb_loading.remove(&ws_owned);
                    shell
                        .home_project_thumbs
                        .insert(ws_owned.clone(), thumb_res.map(Arc::new));
                }
                if let Some(snap) = snap_res {
                    shell.project_snapshots.upsert(&ws_owned, snap);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_project_thumb_box(
        &self,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.home_project_thumb_loading.contains(path) {
            return Some(
                Skeleton::new()
                    .w(px(124.0))
                    .h(px(175.0))
                    .rounded(cx.theme().radius)
                    .into_any_element(),
            );
        }
        let thumb = self.home_project_thumbs.get(path)?.as_ref()?;
        let path_open = path.to_path_buf();
        Some(
            div()
                .id("home-project-latest-thumb")
                .w(px(124.0))
                .h(px(175.0))
                .flex_shrink_0()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(gpui_kit::gpui::white())
                .overflow_hidden()
                .shadow_sm()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, win, cx| {
                    this.select_home_project(Some(path_open.clone()), cx);
                    this.open_home_project_in_editor(win, cx);
                }))
                .child(
                    img(Arc::clone(thumb))
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
        )
    }
}

fn render_project_thumbnail(
    typst_bin: &std::path::Path,
    ws_root: &std::path::Path,
) -> Option<Image> {
    if let Some(pdf_path) = find_dist_pdf(ws_root)
        && let Some(img) = rasterize_pdf_first_page(&pdf_path)
    {
        return Some(img);
    }
    if let Some(entry) = resolve_project_typst_entry(ws_root)
        && let Some(img) = render_first_page_png(typst_bin, ws_root, &entry)
    {
        return Some(img);
    }
    if let Some(md_entry) = resolve_project_markdown_entry(ws_root) {
        return render_markdown_first_page_png(typst_bin, ws_root, &md_entry);
    }
    None
}

fn find_dist_pdf(ws_root: &std::path::Path) -> Option<PathBuf> {
    let dist = ws_root.join("dist");
    let entries = std::fs::read_dir(dist).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            return Some(p);
        }
    }
    None
}

fn rasterize_pdf_first_page(pdf_path: &std::path::Path) -> Option<Image> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let prefix = std::env::temp_dir().join(format!("folio-pdf-thumb-{stamp}"));
    let out_png = prefix.with_extension("png");
    let output = std::process::Command::new("pdftoppm")
        .arg("-png")
        .arg("-f")
        .arg("1")
        .arg("-l")
        .arg("1")
        .arg("-r")
        .arg("120")
        .arg("-singlefile")
        .arg(pdf_path)
        .arg(&prefix)
        .output()
        .ok()?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&out_png);
        return None;
    }
    let bytes = std::fs::read(&out_png).ok()?;
    let _ = std::fs::remove_file(&out_png);
    Some(Image::from_bytes(ImageFormat::Png, bytes))
}

fn resolve_project_typst_entry(ws_root: &std::path::Path) -> Option<PathBuf> {
    for rel in ["typst/main.typ", "main.typ"] {
        let candidate = ws_root.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn resolve_project_markdown_entry(ws_root: &std::path::Path) -> Option<PathBuf> {
    let index = ws_root.join("content/index.md");
    if index.is_file() {
        return Some(index);
    }
    let content_dir = ws_root.join("content");
    let mut mds: Vec<PathBuf> = std::fs::read_dir(content_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        })
        .collect();
    mds.sort();
    mds.into_iter().next()
}

fn render_markdown_first_page_png(
    typst_bin: &std::path::Path,
    ws_root: &std::path::Path,
    md_path: &std::path::Path,
) -> Option<Image> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp_typ = std::env::temp_dir().join(format!("folio-md-thumb-{stamp}.typ"));
    let pandoc = std::process::Command::new("pandoc")
        .arg(md_path)
        .arg("--from=markdown")
        .arg("--to=typst")
        .arg("-o")
        .arg(&tmp_typ)
        .output()
        .ok()?;
    if !pandoc.status.success() {
        let _ = std::fs::remove_file(&tmp_typ);
        return None;
    }
    let img = render_first_page_png(typst_bin, ws_root, &tmp_typ);
    let _ = std::fs::remove_file(&tmp_typ);
    img
}

fn render_first_page_png(
    typst_bin: &std::path::Path,
    ws_root: &std::path::Path,
    entry: &std::path::Path,
) -> Option<Image> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let out_path = std::env::temp_dir().join(format!("folio-thumb-{stamp}.png"));
    let output = std::process::Command::new(typst_bin)
        .arg("compile")
        .arg("--root")
        .arg(ws_root)
        .arg("--pages")
        .arg("1")
        .arg("--format")
        .arg("png")
        .arg("--ppi")
        .arg("144")
        .arg(entry)
        .arg(&out_path)
        .output()
        .ok()?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&out_path);
        return None;
    }
    let bytes = std::fs::read(&out_path).ok()?;
    let _ = std::fs::remove_file(&out_path);
    Some(Image::from_bytes(ImageFormat::Png, bytes))
}
