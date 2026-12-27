use crate::shell::FolioShell;
use folio_kernel::DocumentId;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::gpui::{Context, ParentElement as _, Styled as _, Window, div, px};

impl FolioShell {
    pub(super) fn replace_doc_span(
        &mut self,
        doc: &DocumentId,
        start: usize,
        end: usize,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ws) = &mut self.workspace
            && let Some(buf) = ws.buffer(doc)
        {
            let text = buf.text();
            let s = start.min(text.len());
            let e = end.min(text.len());
            let mut updated = String::with_capacity(text.len() + replacement.len());
            updated.push_str(&text[..s]);
            updated.push_str(replacement);
            updated.push_str(&text[e..]);
            self.syncing_editor = true;
            for pe in self.pane_editors.values() {
                if pe.doc_id.as_ref() == Some(doc) {
                    pe.editor.update(cx, |st, cx| {
                        st.replace_all(updated.clone(), window, cx);
                    });
                }
            }
            self.syncing_editor = false;
        }
    }

    pub(super) fn remove_doc_line_at(
        &mut self,
        doc: &DocumentId,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ws) = &mut self.workspace
            && let Some(buf) = ws.buffer(doc)
        {
            let text = buf.text();
            let pos = offset.min(text.len());
            let line_start = text[..pos].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[pos..]
                .find('\n')
                .map_or(text.len(), |i| pos + i + 1);
            let mut updated = String::with_capacity(text.len());
            updated.push_str(&text[..line_start]);
            updated.push_str(&text[line_end..]);
            self.syncing_editor = true;
            for pe in self.pane_editors.values() {
                if pe.doc_id.as_ref() == Some(doc) {
                    pe.editor.update(cx, |st, cx| {
                        st.replace_all(updated.clone(), window, cx);
                    });
                }
            }
            self.syncing_editor = false;
        }
    }

    fn pick_project_image_and_replace(
        &self,
        doc: DocumentId,
        span: folio_kernel::SourceSpan,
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
            let Some(picked) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |shell, win, cx| {
                let Some(ws_root) = shell.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
                    return;
                };
                let rel_from_root = picked
                    .strip_prefix(&ws_root)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"));
                let Some(rel_path) = rel_from_root else {
                    return;
                };
                let doc_dir = std::path::Path::new(doc.as_str()).parent();
                let final_ref = if let Some(dir) = doc_dir.filter(|d| !d.as_os_str().is_empty()) {
                    let depth = dir.components().count();
                    format!("{}{}", "../".repeat(depth), rel_path)
                } else {
                    rel_path
                };
                shell.replace_doc_span(&doc, span.start(), span.end(), &final_ref, win, cx);
            });
        })
        .detach();
    }

    pub(super) fn push_image_issue_toast(
        &self,
        diag: &folio_kernel::Diagnostic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let code = diag.code().as_str();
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
        let target_path = self
            .workspace
            .as_ref()
            .and_then(|ws| ws.buffer(diag.document_id()))
            .map(|b| {
                let text = b.text();
                let s = diag.span().start().min(text.len());
                let e = diag.span().end().min(text.len());
                text[s..e].trim().to_owned()
            })
            .unwrap_or_default();

        let shell_ent = cx.entity();
        let doc = diag.document_id().clone();
        let span = diag.span();

        if code == "folio.remote_image" {
            let title = self.t(&LocalizedMessage::new(keys::IMAGE_REMOTE_TITLE));
            let desc = diag.hint().map(|h| self.t(h)).unwrap_or_default();
            let choose_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_CHOOSE_PROJECT));
            let send_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_SEND_TO_AGENT));
            let agent_summary = format!("{title} ({doc_path}:{line_num}): {desc}");
            let sh1 = shell_ent.clone();
            let sh2 = shell_ent;
            let doc1 = doc;
            let notif = Notification::error(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = sh1.clone();
                    let d = doc1.clone();
                    let n_ent = cx.entity();
                    Button::new("img-remote-choose")
                        .outline()
                        .small()
                        .label(choose_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.pick_project_image_and_replace(d.clone(), span, win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                })
                .action(move |_, _, cx| {
                    let sh = sh2.clone();
                    let msg = agent_summary.clone();
                    let n_ent = cx.entity();
                    Button::new("img-remote-agent")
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
        } else if code == "folio.outside_project_image" {
            let title = self.t(&LocalizedMessage::new(keys::IMAGE_OUTSIDE_PROJECT_TITLE));
            let desc = diag.hint().map(|h| self.t(h)).unwrap_or_default();
            let copy_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_BRING_COPY));
            let choose_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_CHOOSE_PROJECT));
            let sh1 = shell_ent.clone();
            let sh2 = shell_ent;
            let doc1 = doc.clone();
            let doc2 = doc;
            let ext_src = target_path;
            let notif = Notification::error(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = sh1.clone();
                    let d = doc1.clone();
                    let src = ext_src.clone();
                    let n_ent = cx.entity();
                    Button::new("img-outside-copy")
                        .outline()
                        .small()
                        .label(copy_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                let Some(ws_root) =
                                    s.workspace.as_ref().map(|w| w.root().to_path_buf())
                                else {
                                    return;
                                };
                                let src_path = std::path::PathBuf::from(&src);
                                let abs_src = if src_path.is_absolute() {
                                    src_path
                                } else if let Some(dir) =
                                    std::path::Path::new(d.as_str()).parent()
                                {
                                    ws_root.join(dir).join(&src_path)
                                } else {
                                    ws_root.join(&src_path)
                                };
                                if let Some(fname) = abs_src.file_name() {
                                    let assets_dir = ws_root.join("assets");
                                    let _ = std::fs::create_dir_all(&assets_dir);
                                    let dest = assets_dir.join(fname);
                                    if std::fs::copy(&abs_src, &dest).is_ok() {
                                        let rel = format!(
                                            "assets/{}",
                                            fname.to_string_lossy()
                                        );
                                        let doc_dir =
                                            std::path::Path::new(d.as_str()).parent();
                                        let final_ref = if let Some(dir) =
                                            doc_dir.filter(|p| !p.as_os_str().is_empty())
                                        {
                                            let depth = dir.components().count();
                                            format!("{}{}", "../".repeat(depth), rel)
                                        } else {
                                            rel
                                        };
                                        s.replace_doc_span(
                                            &d,
                                            span.start(),
                                            span.end(),
                                            &final_ref,
                                            win,
                                            cx,
                                        );
                                    }
                                }
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                })
                .action(move |_, _, cx| {
                    let sh = sh2.clone();
                    let d = doc2.clone();
                    let n_ent = cx.entity();
                    Button::new("img-outside-choose")
                        .outline()
                        .small()
                        .label(choose_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.pick_project_image_and_replace(d.clone(), span, win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif, cx);
        } else if code == "folio.missing_asset" {
            let title = self.t(
                &LocalizedMessage::new(keys::IMAGE_MISSING_TITLE)
                    .with_arg("path", target_path),
            );
            let desc = self.t(
                &LocalizedMessage::new(keys::IMAGE_MISSING_DETAIL)
                    .with_arg("file", doc_path)
                    .with_arg("line", line_num as i64),
            );
            let choose_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_CHOOSE_OTHER));
            let remove_lbl = self.t(&LocalizedMessage::new(keys::IMAGE_ACTION_REMOVE_FROM_TEXT));
            let sh1 = shell_ent.clone();
            let sh2 = shell_ent;
            let doc1 = doc.clone();
            let doc2 = doc;
            let notif = Notification::error(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = sh1.clone();
                    let d = doc1.clone();
                    let n_ent = cx.entity();
                    Button::new("img-missing-choose")
                        .outline()
                        .small()
                        .label(choose_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.pick_project_image_and_replace(d.clone(), span, win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                })
                .action(move |_, _, cx| {
                    let sh = sh2.clone();
                    let d = doc2.clone();
                    let n_ent = cx.entity();
                    Button::new("img-missing-remove")
                        .outline()
                        .small()
                        .label(remove_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.remove_doc_line_at(&d, span.start(), win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif, cx);
        }
    }

    pub(super) fn push_typst_block_toast(
        &self,
        diag: &folio_kernel::Diagnostic,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(diag.message());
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
        let hint_text = diag
            .hint()
            .map(|h| self.t(h).to_string())
            .unwrap_or_default();

        if diag.message().key() == &keys::TYPST_BLOCK_MISSING_PKG {
            let see_lbl = self.t(&LocalizedMessage::new(keys::TYPST_BLOCK_ACTION_SEE_EXAMPLE));
            let shell_ent = cx.entity();
            let notif = Notification::error(hint_text)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = shell_ent.clone();
                    let n_ent = cx.entity();
                    Button::new("typst-pkg-see-example")
                        .outline()
                        .small()
                        .label(see_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.open_typst_table_example_dialog(win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif, cx);
        } else if diag.message().key() == &keys::TYPST_BLOCK_UNKNOWN_FIELD
            && let Some(suggestion) = diag
                .hint()
                .and_then(|h| h.args().iter().find(|(k, _)| *k == "suggestion"))
                .map(|(_, v)| match v {
                    folio_kernel::i18n::MessageArg::Text(s) => s.to_string(),
                    folio_kernel::i18n::MessageArg::Integer(n) => n.to_string(),
                    folio_kernel::i18n::MessageArg::Float(f) => f.to_string(),
                })
        {
            let desc = format!("{doc_path}, línea {line_num}. {hint_text}");
            let fix_lbl = self.t(
                &LocalizedMessage::new(keys::TYPST_BLOCK_ACTION_FIX_FIELD)
                    .with_arg("suggestion", suggestion.clone()),
            );
            let shell_ent = cx.entity();
            let target_doc = diag.document_id().clone();
            let span = diag.span();
            let notif = Notification::error(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = shell_ent.clone();
                    let doc = target_doc.clone();
                    let repl = suggestion.clone();
                    let n_ent = cx.entity();
                    Button::new("typst-field-quick-fix")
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
            window.push_notification(notif, cx);
        } else {
            let desc = format!("{doc_path}, línea {line_num}. {hint_text}");
            let send_lbl = self.t(&LocalizedMessage::new(keys::TYPST_BLOCK_ACTION_SEND_AGENT));
            let shell_ent = cx.entity();
            let diag_summary = format!("{title} ({doc_path}:{line_num}): {hint_text}");
            let notif = Notification::error(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh = shell_ent.clone();
                    let txt = diag_summary.clone();
                    let n_ent = cx.entity();
                    Button::new("typst-block-send-agent")
                        .outline()
                        .small()
                        .label(send_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh.update(cx, |s, cx| {
                                s.send_diagnostics_to_active_agent(&txt, win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif, cx);
        }
    }

    fn open_typst_table_example_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(&LocalizedMessage::new(keys::TYPST_BLOCK_EXAMPLE_TITLE));
        let close_lbl = self.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_CLOSE));
        let example = "\
```{=typst}
#table(
  columns: 3,
  table.header([Edificio], [Cerradas], [Abiertas]),
  table.cell(colspan: 2)[Resumen combinado], [Valor],
  [Norte], [1 480], [610],
)
```";
        window.open_dialog(cx, move |dialog, _, cx| {
            dialog
                .title(title.clone())
                .w(px(500.0))
                .child(
                    div()
                        .p_3()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().secondary.opacity(0.4))
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(example),
                )
                .footer(
                    div().w_full().h_flex().justify_end().child(
                        Button::new("typst-example-close")
                            .primary()
                            .small()
                            .label(close_lbl.clone())
                            .on_click(|_, win, cx| {
                                win.close_dialog(cx);
                            }),
                    ),
                )
        });
    }
}
