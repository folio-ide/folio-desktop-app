use super::super::super::super::*;
use crate::shell::render::home::snapshots;
use folio_authoring::workspace::render_project_thumbnail_png;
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
        snap.diagnostics_count = self.unified_diagnostics().len();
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
            .engines.active_binaries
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
                    render_project_thumbnail_png(&typst_bin, &ws_bg)
                        .map(|bytes| Image::from_bytes(ImageFormat::Png, bytes))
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
