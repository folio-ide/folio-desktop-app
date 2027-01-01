use super::super::super::build_typst_resolver;
use crate::shell::FolioShell;
use folio_authoring::typst::{
    collect_bundle_diagram_failures, export_bundle_items_docx, export_bundle_items_pdf,
};
use folio_kernel::ExportFormat;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};
use gpui_kit::gpui::{Anchor, ClickEvent, Context, IntoElement as _, Window};

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn export_pdf_studio(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pdf_studio.exporting {
            return;
        }
        let Some(ws) = &self.workspace else {
            return;
        };
        let (_engine_id, engine, uses_typst_bundle) = match self.resolve_pdf_studio_engine() {
            Ok(resolved) => resolved,
            Err(msg) => {
                self.pdf_studio.debounce_task = None;
                self.pdf_studio.compiling = false;
                self.pdf_studio.document = None;
                self.pdf_studio.page_count = 0;
                self.pdf_studio.clear_page_cache();
                self.pdf_studio.error = Some(msg);
                cx.notify();
                return;
            }
        };
        let items = self.collect_pdf_bundle_items();
        let non_typst_snapshot =
            (!uses_typst_bundle).then(|| self.primary_non_typst_snapshot()).flatten();
        if (uses_typst_bundle && items.is_empty())
            || (!uses_typst_bundle && non_typst_snapshot.is_none())
        {
            return;
        }
        let outputs_dir = ws.root().join("outputs");
        let default_dir = if outputs_dir.is_dir() {
            outputs_dir
        } else {
            ws.root().to_path_buf()
        };
        let default_name = ws.root().file_name().map_or_else(
            || "document.pdf".to_owned(),
            |n| format!("{}.pdf", n.to_string_lossy()),
        );
        self.pdf_studio.config.pandoc_bin = self.resolved_engine("pandoc").map(|tc| tc.binary_path);
        self.pdf_studio.config.typst_bin = self.resolved_engine("typst").map(|tc| tc.binary_path);
        self.pdf_studio.config.workspace_root = Some(ws.root().to_path_buf());
        let resolver = build_typst_resolver(ws, None);
        let config = self.pdf_studio.config.clone();
        let failed_diagrams = collect_bundle_diagram_failures(&items);
        let receiver = cx.prompt_for_new_path(&default_dir, Some(&default_name));

        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(dest))) = receiver.await else {
                return;
            };
            let progress_pct = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(15));
            let progress_bg = std::sync::Arc::clone(&progress_pct);
            let _ = this.update(cx, |shell, cx| {
                shell.pdf_studio.exporting = true;
                shell.pdf_studio.export_progress_pct = Some(15.0);
                shell.pdf_studio.export_stage = Some(
                    shell
                        .t(&LocalizedMessage::new(keys::PDF_EXPORT_STAGE_PREPARING))
                        .to_string(),
                );
                shell.pdf_studio.error = None;
                cx.notify();
            });
            let progress_ticker = Self::spawn_pdf_export_ticker(this.clone(), &progress_pct, cx);
            let dest_for_msg = dest.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    progress_bg.store(35, std::sync::atomic::Ordering::Relaxed);
                    let bytes = if uses_typst_bundle {
                        export_bundle_items_pdf(engine.as_ref(), &items, &config, &resolver)
                            .map_err(|err| err.to_string())?
                    } else if let Some(snap) = non_typst_snapshot {
                        engine
                            .export(&snap, &resolver, ExportFormat::Pdf)
                            .map_err(|err| err.to_string())?
                    } else {
                        unreachable!()
                    };
                    progress_bg.store(92, std::sync::atomic::Ordering::Relaxed);
                    folio_authoring::workspace::write_file_bytes(&dest, &bytes)
                        .map_err(|err| err.to_string())?;
                    progress_bg.store(100, std::sync::atomic::Ordering::Relaxed);
                    Ok::<(), String>(())
                })
                .await;
            drop(progress_ticker);

            let _ = this.update_in(cx, |shell, window, cx| {
                shell.pdf_studio.exporting = false;
                shell.pdf_studio.export_progress_pct = None;
                shell.pdf_studio.export_stage = None;
                match result {
                    Ok(()) => {
                        shell.pdf_studio.error = None;
                        shell.pdf_studio.status_note = None;
                        shell.pdf_studio.last_exported_path = Some(dest_for_msg.clone());
                        let msg = shell.t(&LocalizedMessage::new(keys::PDF_EXPORT_SUCCESS)
                            .with_arg("path", dest_for_msg.to_string_lossy().into_owned()));
                        shell.push_pdf_export_notification(
                            &dest_for_msg,
                            msg.to_string(),
                            window,
                            cx,
                        );
                        if !failed_diagrams.is_empty() {
                            shell.push_diagram_export_warning(&failed_diagrams, window, cx);
                        }
                    }
                    Err(err) => {
                        shell.pdf_studio.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn push_pdf_export_notification(
        &self,
        dest: &std::path::Path,
        message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct PdfExportNotification;

        let open_url = folio_kernel::path_to_file_uri(dest);
        let folder_url = dest
            .parent()
            .map_or_else(|| open_url.clone(), folio_kernel::path_to_file_uri);
        let title_lbl = self.t(&LocalizedMessage::new(keys::PDF_EXPORT_TITLE));
        let folder_lbl = self.t(&LocalizedMessage::new(keys::PDF_EXPORT_FOLDER));
        let open_lbl = self.t(&LocalizedMessage::new(keys::PDF_EXPORT_OPEN));

        let notification = Notification::new()
            .id::<PdfExportNotification>()
            .with_type(NotificationType::Success)
            .placement(Anchor::BottomRight)
            .autohide(false)
            .title(title_lbl)
            .message(message)
            .content(move |_, _, cx| {
                let url = folder_url.clone();
                let notif_entity = cx.entity();
                Button::new("pdf-export-notif-folder")
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::FolderOpen)
                    .label(folder_lbl.clone())
                    .on_click(move |_, win, app| {
                        app.open_url(&url);
                        notif_entity.update(app, |notif, cx| notif.dismiss(win, cx));
                    })
                    .into_any_element()
            })
            .action(move |_, _, cx| {
                let url = open_url.clone();
                let notif_entity = cx.entity();
                Button::new("pdf-export-notif-open")
                    .primary()
                    .icon(LucideIcon::ExternalLink)
                    .label(open_lbl.clone())
                    .on_click(move |_, win, app| {
                        app.open_url(&url);
                        notif_entity.update(app, |notif, cx| notif.dismiss(win, cx));
                    })
            });

        window.push_notification(notification, cx);
    }

    pub(crate) fn export_word_studio(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pdf_studio.exporting {
            return;
        }
        let Some(ws) = &self.workspace else {
            return;
        };
        let Some(pandoc_tc) = self.resolved_engine("pandoc") else {
            self.pdf_studio.error = Some(
                "Pandoc is required to export to Word (.docx). Install Pandoc in Settings → Engines."
                    .to_owned(),
            );
            cx.notify();
            return;
        };
        let items = self.collect_pdf_bundle_items();
        if items.is_empty() {
            return;
        }
        let outputs_dir = ws.root().join("outputs");
        let default_dir = if outputs_dir.is_dir() {
            outputs_dir
        } else {
            ws.root().to_path_buf()
        };
        let default_name = ws.root().file_name().map_or_else(
            || "document.docx".to_owned(),
            |n| format!("{}.docx", n.to_string_lossy()),
        );
        let ws_root = Some(ws.root().to_path_buf());
        let pandoc_bin = pandoc_tc.binary_path;
        let receiver = cx.prompt_for_new_path(&default_dir, Some(&default_name));

        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(dest))) = receiver.await else {
                return;
            };
            let _ = this.update(cx, |shell, cx| {
                shell.pdf_studio.exporting = true;
                shell.pdf_studio.error = None;
                cx.notify();
            });
            let dest_for_msg = dest.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    export_bundle_items_docx(
                        &pandoc_bin,
                        &items,
                        ws_root.as_deref(),
                        &dest,
                    )
                    .map_err(|err| err.to_string())
                })
                .await;

            let _ = this.update_in(cx, |shell, window, cx| {
                shell.pdf_studio.exporting = false;
                match result {
                    Ok(report) => {
                        shell.pdf_studio.error = None;
                        shell.pdf_studio.last_exported_path = Some(dest_for_msg.clone());
                        let title = shell.t(&LocalizedMessage::new(keys::WORD_EXPORT_TITLE));
                        let msg = shell.t(
                            &LocalizedMessage::new(keys::PDF_EXPORT_SUCCESS)
                                .with_arg("path", dest_for_msg.to_string_lossy().into_owned()),
                        );
                        let notification = Notification::new()
                            .id::<Self>()
                            .with_type(NotificationType::Success)
                            .placement(Anchor::BottomRight)
                            .title(title)
                            .message(msg)
                            .autohide(true);
                        window.push_notification(notification, cx);
                        if !report.failed_diagrams.is_empty() {
                            shell.push_diagram_export_warning(
                                &report.failed_diagrams,
                                window,
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        shell.pdf_studio.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn push_diagram_export_warning(
        &self,
        failed: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        struct DiagramExportWarning;
        let title = self.t(&LocalizedMessage::new(keys::PDF_EXPORT_DIAGRAMS_WARN_TITLE));
        let body = failed.join("\n");
        let notification = Notification::new()
            .id::<DiagramExportWarning>()
            .with_type(NotificationType::Warning)
            .placement(Anchor::BottomRight)
            .title(title)
            .message(body)
            .autohide(false);
        window.push_notification(notification, cx);
    }

    fn spawn_pdf_export_ticker(
        shell_entity: gpui_kit::WeakEntity<Self>,
        progress_pct: &std::sync::Arc<std::sync::atomic::AtomicU8>,
        cx: &gpui_kit::AsyncApp,
    ) -> gpui_kit::Task<()> {
        let ticker_pct = std::sync::Arc::clone(progress_pct);
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
                let current = ticker_pct.load(std::sync::atomic::Ordering::Relaxed);
                if (35..85).contains(&current) {
                    let next = current.saturating_add(4).min(85);
                    ticker_pct.store(next, std::sync::atomic::Ordering::Relaxed);
                }
                let latest = ticker_pct.load(std::sync::atomic::Ordering::Relaxed);
                let stage_key = if latest >= 90 {
                    keys::PDF_EXPORT_STAGE_WRITING
                } else if latest >= 35 {
                    keys::PDF_EXPORT_STAGE_COMPILING
                } else {
                    keys::PDF_EXPORT_STAGE_PREPARING
                };
                if shell_entity
                    .update(cx, |shell, cx| {
                        if !shell.pdf_studio.exporting {
                            return;
                        }
                        shell.pdf_studio.export_progress_pct = Some(f32::from(latest));
                        shell.pdf_studio.export_stage =
                            Some(shell.t(&LocalizedMessage::new(stage_key)).to_string());
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
    }
}
