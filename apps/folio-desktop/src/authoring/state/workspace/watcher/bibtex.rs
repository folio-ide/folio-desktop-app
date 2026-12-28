use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{Context, ParentElement as _, Styled as _, Window, div, px};
use gpui_kit::prelude::FluentBuilder as _;
use std::rc::Rc;

impl FolioShell {
    pub(super) fn push_citation_toast(
        &self,
        diag: &folio_kernel::Diagnostic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(diag.message());
        let desc = diag.hint().map(|h| self.t(h)).unwrap_or_default();
        let doc_path = diag.document_id().as_str().to_owned();
        let line_num = self
            .workspace
            .as_ref()
            .and_then(|ws| ws.buffer(diag.document_id()))
            .map_or(1, |b| {
                let text = b.text();
                let start = diag.span().start().min(text.len());
                text[..start].bytes().filter(|&ch| ch == b'\n').count() + 1
            });
        let suggestion = diag
            .hint()
            .and_then(|h| h.args().iter().find(|(k, _)| *k == "suggestion"))
            .map(|(_, v)| match v {
                folio_kernel::i18n::MessageArg::Text(s) => s.to_string(),
                folio_kernel::i18n::MessageArg::Integer(n) => n.to_string(),
                folio_kernel::i18n::MessageArg::Float(f) => f.to_string(),
            });

        let shell_ent = cx.entity();
        let send_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_SEND_TO_AGENT));
        let agent_summary = format!("{title} ({doc_path}:{line_num}): {desc}");
        let mut notif = Notification::error(desc).title(title);

        if let Some(sugg) = suggestion {
            let fix_lbl = self.t(
                &LocalizedMessage::new(keys::BIB_ACTION_REPLACE_KEY)
                    .with_arg("suggestion", sugg.clone()),
            );
            let doc = diag.document_id().clone();
            let span = diag.span();
            let sh = shell_ent.clone();
            notif = notif.action(move |_, _, cx| {
                let sh = sh.clone();
                let doc = doc.clone();
                let repl = format!("@{sugg}");
                let n_ent = cx.entity();
                Button::new("cite-quick-fix")
                    .outline()
                    .small()
                    .label(fix_lbl.clone())
                    .on_click(move |_, win, cx| {
                        sh.update(cx, |s, cx| {
                            s.replace_doc_span(&doc, span.start(), span.end(), &repl, win, cx);
                        });
                        n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                    })
            });
        }

        notif = notif.action(move |_, _, cx| {
            let sh = shell_ent.clone();
            let msg = agent_summary.clone();
            let n_ent = cx.entity();
            Button::new("cite-send-agent")
                .outline()
                .small()
                .label(send_lbl.clone())
                .on_click(move |_, win, cx| {
                    sh.update(cx, |s, cx| {
                        s.send_diagnostics_to_active_agent(&msg, win, cx);
                    });
                    n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                })
        });

        window.push_notification(notif, cx);
    }

    pub(crate) fn start_import_bibtex_flow(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(bib_path) = paths.into_iter().next() else {
                return;
            };
            let Some(imported_raw) = folio_authoring::workspace::read_file_text(&bib_path) else {
                return;
            };
            let filename = bib_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "library.bib".to_owned());
            let _ = this.update_in(cx, |shell, win, cx| {
                shell.open_import_bibtex_dialog(filename, imported_raw, win, cx);
            });
        })
        .detach();
    }

    fn open_import_bibtex_dialog(
        &self,
        filename: String,
        imported_raw: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let target_bib = ws_root.join("references.bib");
        let existing_raw =
            folio_authoring::workspace::read_file_text(&target_bib).unwrap_or_default();
        let plan = folio_kernel::plan_bibtex_merge(&existing_raw, &imported_raw);

        let title = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_TITLE).with_arg("filename", filename.clone()),
        );
        let summary = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_SUMMARY)
                .with_arg("total", plan.total_imported as i64)
                .with_arg("existing", plan.existing_count as i64),
        );
        let dup_title = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_DUPLICATES_TITLE)
                .with_arg("count", plan.duplicates.len() as i64),
        );
        let dup_desc = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_DUPLICATES_DESC));
        let compare_lbl = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_COMPARE));
        let hide_lbl = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_HIDE_COMPARE));
        let existing_lbl = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_EXISTING_LABEL));
        let incoming_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_INCOMING_LABEL)
                .with_arg("filename", filename),
        );
        let add_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_ADD_COUNT)
                .with_arg("count", plan.new_entries.len() as i64),
        );
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_CANCEL));
        let done_msg = self.t(
            &LocalizedMessage::new(keys::BIB_IMPORT_DONE)
                .with_arg("count", plan.new_entries.len() as i64),
        );

        let show_compare = Rc::new(std::cell::Cell::new(false));
        let shell_ent = cx.entity();
        let duplicates = plan.duplicates;
        let new_entries = plan.new_entries;

        window.open_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            let comparing = show_compare.get();
            let toggle_cmp = Rc::clone(&show_compare);
            let mut body = v_flex()
                .gap(px(12.))
                .child(div().text_sm().text_color(theme.muted_foreground).child(summary.clone()));

            if !duplicates.is_empty() {
                let cmp_btn_label = if comparing {
                    hide_lbl.clone()
                } else {
                    compare_lbl.clone()
                };
                body = body.child(
                    v_flex()
                        .gap(px(8.))
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(theme.secondary)
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    v_flex()
                                        .gap(px(2.))
                                        .child(div().text_sm().font_medium().child(dup_title.clone()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(dup_desc.clone()),
                                        ),
                                )
                                .child(
                                    Button::new("bib-compare-toggle")
                                        .outline()
                                        .small()
                                        .label(cmp_btn_label)
                                        .on_click(move |_, win, cx| {
                                            toggle_cmp.set(!toggle_cmp.get());
                                            win.refresh();
                                            let _ = cx;
                                        }),
                                ),
                        )
                        .when(comparing, |el| {
                            let mut list = v_flex().gap(px(8.)).max_h(px(200.)).overflow_y_scrollbar();
                            for (ex, inc) in &duplicates {
                                list = list.child(
                                    v_flex()
                                        .gap(px(4.))
                                        .p(px(8.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(theme.background)
                                        .child(div().text_xs().font_medium().child(format!("@{}", ex.key)))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(format!("{existing_lbl}: {}", ex.raw.lines().take(2).collect::<Vec<_>>().join(" "))),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(format!("{incoming_lbl}: {}", inc.raw.lines().take(2).collect::<Vec<_>>().join(" "))),
                                        ),
                                );
                            }
                            el.child(list)
                        }),
                );
            }

            let sh = shell_ent.clone();
            let target_path = target_bib.clone();
            let ex_raw = existing_raw.clone();
            let to_add = new_entries.clone();
            let toast_done = done_msg.clone();

            dialog
                .w(px(520.))
                .title(title.clone())
                .child(body)
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("bib-import-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| {
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("bib-import-confirm")
                                .primary()
                                .disabled(to_add.is_empty())
                                .label(add_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    let merged =
                                        folio_kernel::append_bibtex_entries(&ex_raw, &to_add);
                                    if folio_authoring::workspace::write_file_bytes(
                                        &target_path,
                                        merged.as_bytes(),
                                    )
                                    .is_ok()
                                    {
                                        if let Some(parent) = target_path.parent() {
                                            FolioShell::sync_bib_backup(parent);
                                        }
                                        sh.update(cx, |s, cx| {
                                            s.open_workspace_rel_if_exists(
                                                std::path::Path::new("references.bib"),
                                                win,
                                                cx,
                                            );
                                        });
                                        win.push_notification(
                                            Notification::success(toast_done.clone()),
                                            cx,
                                        );
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }
}
