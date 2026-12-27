//! Presentation/application state for the Authoring bounded context.

use crate::authoring::file_tree::FileTree;
use crate::authoring::project_search::search_workspace;
use crate::shell::FolioShell;
use folio_agent::application::migration::inspect_workspace_structure;
use folio_authoring::typst::{
    inspect_style_typ, parse_style_typ,
};
use folio_authoring::workspace::WorkspaceEvent;
use folio_kernel::DocumentId;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};


impl FolioShell {
    pub(crate) fn poll_workspace_watcher(&mut self, cx: &mut Context<Self>) {
        let Some(watcher) = &self.workspace_watcher else {
            return;
        };
        let events: Vec<WorkspaceEvent> = watcher.events().try_iter().collect();
        if events.is_empty() {
            return;
        }

        let mut needs_tree_refresh = false;
        let mut changed_paths = BTreeSet::new();
        for event in events {
            match event {
                WorkspaceEvent::Created(p) | WorkspaceEvent::Removed(p) => {
                    needs_tree_refresh = true;
                    changed_paths.insert(p);
                }
                WorkspaceEvent::Modified(p) => {
                    changed_paths.insert(p);
                }
            }
        }

        let mut reloaded_docs = Vec::new();
        let mut pdf_needs_recompile = false;
        let mut newly_compliant_root = None;
        if let Some(ws) = &mut self.workspace {
            if needs_tree_refresh {
                let _ = ws.refresh_index();
                self.file_tree = FileTree::from_workspace(ws);
                let report = inspect_workspace_structure(ws.root());
                self.migration_banner_visible = !report.is_folio_compliant;
                if report.is_folio_compliant
                    && !ws.root().join(".folio/hooks/guard-structure.sh").exists()
                {
                    newly_compliant_root = Some(ws.root().to_path_buf());
                }
            }

            for rel in &changed_paths {
                if Self::workspace_file_violates_policy(ws.root(), rel) {
                    self.migration_banner_visible = true;
                }
                let doc_id = DocumentId::from_path(rel);
                let is_self_save = self
                    .recent_self_saved
                    .get(&doc_id)
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
                if ws.reload_clean_buffer(&doc_id) {
                    reloaded_docs.push(doc_id.clone());
                    self.pending_editor_reloads.insert(doc_id.clone());
                    if !is_self_save {
                        let fname = rel
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or_else(|| doc_id.as_str())
                            .to_owned();
                        self.pending_external_notices.push_back((doc_id.clone(), fname));
                    }
                } else if !is_self_save
                    && let Some(buf) = ws.buffer(&doc_id)
                    && buf.is_dirty()
                    && let Ok(disk_text) = std::fs::read_to_string(ws.root().join(rel))
                    && disk_text != buf.text()
                {
                    let already_same = self
                        .external_conflicts
                        .get(&doc_id)
                        .is_some_and(|prev| prev == &disk_text);
                    if !already_same {
                        self.external_conflicts.insert(doc_id.clone(), disk_text);
                        if !self.pending_conflict_dialogs.contains(&doc_id) {
                            self.pending_conflict_dialogs.push_back(doc_id.clone());
                        }
                    }
                }
                let ext = rel
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase);
                let is_studio_input = matches!(
                    ext.as_deref(),
                    Some("typ" | "md" | "markdown" | "tex" | "bib" | "png" | "jpg" | "jpeg" | "svg")
                );
                if is_studio_input {
                    if rel.file_name().is_some_and(|n| n == "references.bib") {
                        Self::sync_bib_backup(ws.root());
                    }
                    if self.pdf_studio.open || self.doc_viewer_open {
                        pdf_needs_recompile = true;
                        if self.pdf_studio.style_template.as_deref() == Some(rel.as_path()) {
                            let style_src = ws
                                .buffer(&DocumentId::from_path(rel))
                                .map(folio_authoring::workspace::DocumentBuffer::text)
                                .or_else(|| std::fs::read_to_string(ws.root().join(rel)).ok());
                            if let Some(src) = style_src {
                                self.pdf_studio.style_caps = inspect_style_typ(&src);
                                parse_style_typ(&src, &mut self.pdf_studio.config);
                            }
                        }
                    }
                }
            }
        }

        if needs_tree_refresh {
            self.sync_explorer_tree(cx);
            self.refresh_assets_catalog_if_open();
        }
        let has_preview_tab = self.pane_tree.pane_ids().into_iter().any(|pid| {
            self.pane_tree
                .active_tab_of(pid)
                .is_some_and(crate::authoring::pane_tree::PaneTab::is_preview)
        });
        for doc_id in &reloaded_docs {
            if self.preview_open || has_preview_tab {
                self.refresh_preview_for_doc(doc_id, cx);
            }
        }
        if reloaded_docs.is_empty() && (self.preview_open || has_preview_tab) {
            self.refresh_preview_for_active(cx);
        }
        if let Some(ws_root) = newly_compliant_root
            && self.is_workspace_trusted(&ws_root)
        {
            let custom_agents = self.config.agent.external_agents.clone();
            Self::provision_workspace_guardrails(ws_root, custom_agents, cx);
        }
        if pdf_needs_recompile {
            self.recompile_pdf_studio(cx);
        }
        self.refresh_git_data(cx);
        cx.notify();
    }

    fn workspace_file_violates_policy(ws_root: &Path, rel: &Path) -> bool {
        let abs = ws_root.join(rel);
        let Ok(content) = std::fs::read_to_string(&abs) else {
            return false;
        };
        match folio_agent::application::guardrails::validate_workspace_write(
            ws_root, rel, &content,
        ) {
            folio_agent::application::guardrails::WritePolicyVerdict::Deny(_) => true,
            folio_agent::application::guardrails::WritePolicyVerdict::Allow { warnings } => {
                !warnings.is_empty()
            }
        }
    }

    pub(crate) fn flush_pending_editor_reloads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.pending_editor_reloads.is_empty() {
            let pending = std::mem::take(&mut self.pending_editor_reloads);
            if let Some(ws) = &self.workspace {
                self.syncing_editor = true;
                for doc_id in pending {
                    if let Some(text) = ws
                        .buffer(&doc_id)
                        .map(folio_authoring::workspace::DocumentBuffer::text)
                    {
                        for pe in self.pane_editors.values() {
                            if pe.doc_id.as_ref() == Some(&doc_id) {
                                pe.editor.update(cx, |state, cx| {
                                    state.set_value(&text, window, cx);
                                });
                            }
                        }
                    }
                }
                self.syncing_editor = false;
            }
        }

        while let Some((_doc_id, fname)) = self.pending_external_notices.pop_front() {
            let title = self.t(
                &LocalizedMessage::new(keys::EDITOR_EXTERNAL_UPDATED_TITLE)
                    .with_arg("file", fname),
            );
            let desc = self.t(&LocalizedMessage::new(keys::EDITOR_EXTERNAL_UPDATED_DESC));
            window.push_notification(Notification::info(desc).title(title), cx);
        }

        if let Some((err_doc, reason)) = self.pending_save_error_toast.take() {
            let fname = Path::new(err_doc.as_str())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_else(|| err_doc.as_str())
                .to_owned();
            let title = self.t(
                &LocalizedMessage::new(keys::EDITOR_SAVE_ERROR_TITLE).with_arg("file", fname),
            );
            let desc = self.t(
                &LocalizedMessage::new(keys::EDITOR_SAVE_ERROR_DESC).with_arg("reason", reason),
            );
            let retry_lbl = self.t(&LocalizedMessage::new(keys::EDITOR_SAVE_ERROR_RETRY));
            let copy_lbl = self.t(&LocalizedMessage::new(keys::EDITOR_SAVE_ERROR_SAVE_COPY));
            let shell_retry = cx.entity();
            let shell_copy = cx.entity();
            let doc_copy = err_doc.clone();

            let notif_retry = Notification::error(desc.clone())
                .title(title.clone())
                .action(move |_, _, cx| {
                    let sh_r = shell_retry.clone();
                    let n_ent = cx.entity();
                    Button::new("save-err-retry")
                        .outline()
                        .xsmall()
                        .label(retry_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh_r.update(cx, |s, cx| {
                                s.save_all_dirty_buffers(cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif_retry, cx);

            let notif_copy = Notification::warning(desc)
                .title(title)
                .action(move |_, _, cx| {
                    let sh_c = shell_copy.clone();
                    let dc = doc_copy.clone();
                    let n_ent = cx.entity();
                    Button::new("save-err-copy")
                        .outline()
                        .xsmall()
                        .label(copy_lbl.clone())
                        .on_click(move |_, win, cx| {
                            sh_c.update(cx, |s, cx| {
                                s.save_document_copy(dc.clone(), win, cx);
                            });
                            n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                        })
                });
            window.push_notification(notif_copy, cx);
        }

        if let Some(conflict_doc) = self.pending_conflict_dialogs.pop_front() {
            self.open_external_conflict_dialog(conflict_doc, window, cx);
        }

        while let Some(diag) = self.pending_typst_block_toasts.pop_front() {
            self.push_typst_block_toast(&diag, window, cx);
        }

        while let Some(diag) = self.pending_image_issue_toasts.pop_front() {
            self.push_image_issue_toast(&diag, window, cx);
        }

        while let Some(diag) = self.pending_citation_toasts.pop_front() {
            self.push_citation_toast(&diag, window, cx);
        }

        struct AcpInstallNotification;

        while let Some(agent) = self.pending_acp_progress_toasts.pop_front() {
            if !self.installing_acp_ids.contains(&agent.id) {
                continue;
            }
            let title = self.t(
                &LocalizedMessage::new(keys::AGENTS_INSTALL_IN_PROGRESS)
                    .with_arg("name", agent.name.clone()),
            );
            let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCEL));
            let id_key: SharedString = agent.id.clone().into();
            let id_bar: SharedString = format!("acp-toast-bar-{}", agent.id).into();
            let id_cancel = agent.id.clone();
            let sh = cx.entity();
            let sh_content = sh.clone();
            let ag_content = agent.clone();

            let notif = Notification::new()
                .id1::<AcpInstallNotification>(id_key)
                .with_type(gpui_kit::component::notification::NotificationType::Info)
                .autohide(false)
                .title(title)
                .content(move |_, _, cx| {
                    let shell = sh_content.read(cx);
                    let (detail, pct, indeterminate) =
                        crate::agent::views::settings_providers::acp_card::acp_install_progress_view(
                            shell,
                            &ag_content,
                        );
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .child(
                            gpui_kit::component::progress::Progress::new(id_bar.clone())
                                .xsmall()
                                .loading(indeterminate)
                                .value(pct)
                                .color(cx.theme().primary),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(detail),
                        )
                        .into_any_element()
                })
                .action(move |_, _, _| {
                    let sh = sh.clone();
                    let id_c = id_cancel.clone();
                    Button::new("acp-toast-cancel")
                        .outline()
                        .small()
                        .label(cancel_lbl.clone())
                        .on_click(move |_, _, cx| {
                            sh.update(cx, |s, cx| {
                                s.cancel_acp_install(&id_c, cx);
                            });
                        })
                });
            window.push_notification(notif, cx);
        }

        while let Some((ok, agent, err_reason)) = self.pending_acp_install_toasts.pop_front() {
            let id_key: SharedString = agent.id.clone().into();
            if ok {
                let title = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_DONE_TITLE)
                        .with_arg("name", agent.name.clone()),
                );
                let desc = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_DONE_DESC)
                        .with_arg("name", agent.name.clone()),
                );
                let open_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_OPEN_BTN));
                let sh = cx.entity();
                let kind = folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                    id: agent.id.clone(),
                    name: agent.name.clone(),
                };
                let notif = Notification::success(desc)
                    .id1::<AcpInstallNotification>(id_key)
                    .title(title)
                    .action(move |_, _, cx| {
                        let sh = sh.clone();
                        let k = kind.clone();
                        let n_ent = cx.entity();
                        Button::new("acp-install-open")
                            .outline()
                            .small()
                            .label(open_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| {
                                    s.start_new_agent_thread_kind(&k, win, cx);
                                    s.home_section = crate::shell::HomeSection::Compose;
                                    cx.notify();
                                });
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    });
                window.push_notification(notif, cx);
            } else {
                let title = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_FAILED_TITLE)
                        .with_arg("name", agent.name.clone()),
                );
                let desc = self.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_FAILED_DESC)
                        .with_arg("name", agent.name.clone())
                        .with_arg("reason", err_reason.unwrap_or_default()),
                );
                let retry_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_RETRY));
                let sh = cx.entity();
                let ag = agent.clone();
                let notif = Notification::error(desc)
                    .id1::<AcpInstallNotification>(id_key)
                    .title(title)
                    .action(move |_, _, cx| {
                        let sh = sh.clone();
                        let ag = ag.clone();
                        let n_ent = cx.entity();
                        Button::new("acp-install-retry")
                            .outline()
                            .small()
                            .label(retry_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| {
                                    s.install_acp_registry_agent(ag.clone(), cx);
                                });
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    });
                window.push_notification(notif, cx);
            }
        }

        if let Some(agent) = self.pending_acp_login_dialog.take() {
            self.open_acp_login_dialog(agent, window, cx);
        }

        if let Some(model) = self.pending_local_no_tools_dialog.take() {
            self.open_local_no_tools_dialog(model, window, cx);
        }

        while let Some((ok, title, desc)) = self.pending_provider_toasts.pop_front() {
            if ok {
                window.push_notification(Notification::success(desc).title(title), cx);
            } else {
                window.push_notification(Notification::error(desc).title(title), cx);
            }
        }

        if let Some((saved_prompt, saved_files)) = self.pending_restore_agent_prompt.take() {
            if self.agent_prompt_input.read(cx).value().trim().is_empty() {
                self.agent_prompt_input.update(cx, |state, cx| {
                    state.set_value(saved_prompt, window, cx);
                });
            }
            for f in saved_files {
                if !self.agent_panel.attached_files.contains(&f) {
                    self.agent_panel.attached_files.push(f);
                }
            }
        }

        while let Some(toast) = self.pending_acp_auth_toasts.pop_front() {
            match toast {
                crate::agent::panel::AcpAuthToast::SignedIn(name) => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_SIGNED_IN_TITLE)
                            .with_arg("name", name.clone()),
                    );
                    let desc = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_SIGNED_IN_DESC)
                            .with_arg("name", name),
                    );
                    let chat_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_START_CHATTING_BTN));
                    let sh = cx.entity();
                    let notif = Notification::success(desc)
                        .title(title)
                        .action(move |_, _, cx| {
                            let sh = sh.clone();
                            let n_ent = cx.entity();
                            Button::new("acp-auth-start-chat")
                                .outline()
                                .small()
                                .label(chat_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.agent_panel.open = true;
                                        s.home_section = crate::shell::HomeSection::Compose;
                                        cx.notify();
                                    });
                                    n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                                })
                        });
                    window.push_notification(notif, cx);
                }
                crate::agent::panel::AcpAuthToast::FailedOrCancelled { agent_name, reason } => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_FAILED_TITLE)
                            .with_arg("name", agent_name.clone()),
                    );
                    let desc = self.t(
                        &LocalizedMessage::new(keys::AGENTS_AUTH_FAILED_DESC)
                            .with_arg("reason", reason),
                    );
                    let retry_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_RETRY_BTN));
                    let sh = cx.entity();
                    let reg_agent = self
                        .agent_panel
                        .acp_registry
                        .iter()
                        .find(|a| a.name == agent_name || a.id == agent_name)
                        .cloned();
                    let notif = Notification::warning(desc)
                        .title(title)
                        .action(move |_, _, cx| {
                            let sh = sh.clone();
                            let ag = reg_agent.clone();
                            let n_ent = cx.entity();
                            Button::new("acp-auth-retry")
                                .outline()
                                .small()
                                .label(retry_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        if let Some(agent) = ag.clone() {
                                            s.open_acp_login_dialog(agent, win, cx);
                                        } else {
                                            s.agent_panel.open = true;
                                            cx.notify();
                                        }
                                    });
                                    n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                                })
                        });
                    window.push_notification(notif, cx);
                }
                crate::agent::panel::AcpAuthToast::LoggedOut(name) => {
                    let title = self.t(
                        &LocalizedMessage::new(keys::AGENTS_LOGOUT_DONE_TITLE)
                            .with_arg("name", name),
                    );
                    let desc = self.t(&LocalizedMessage::new(keys::AGENTS_LOGOUT_DONE_DESC));
                    window.push_notification(Notification::success(desc).title(title), cx);
                }
            }
        }

        while let Some((name, freed_bytes)) = self.pending_acp_uninstall_toasts.pop_front() {
            let title = self.t(
                &LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_TITLE)
                    .with_arg("name", name),
            );
            let desc = if freed_bytes > 0 {
                let size_str = crate::agent::views::settings_providers::acp_card::format_acp_bytes(freed_bytes);
                self.t(
                    &LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_DESC_SIZE)
                        .with_arg("size", size_str),
                )
            } else {
                self.t(&LocalizedMessage::new(keys::AGENTS_UNINSTALL_DONE_DESC))
            };
            window.push_notification(Notification::success(desc).title(title), cx);
        }

        if let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) {
            let bib_exists = ws_root.join("references.bib").exists();
            if bib_exists {
                self.bib_backup_prompted = false;
            } else if Self::has_bib_backup(&ws_root) && !self.bib_backup_prompted {
                self.bib_backup_prompted = true;
                let title = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_MISSING_TITLE));
                let desc = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_MISSING_DETAIL));
                let restore_lbl = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_RESTORE));
                let create_lbl = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_CREATE_EMPTY));
                let sh1 = cx.entity();
                let sh2 = cx.entity();
                let notif = Notification::error(desc)
                    .title(title)
                    .action(move |_, _, cx| {
                        let sh = sh1.clone();
                        let n_ent = cx.entity();
                        Button::new("bib-toast-restore")
                            .outline()
                            .small()
                            .label(restore_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| s.restore_bib_from_backup(win, cx));
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    })
                    .action(move |_, _, cx| {
                        let sh = sh2.clone();
                        let n_ent = cx.entity();
                        Button::new("bib-toast-create-empty")
                            .outline()
                            .small()
                            .label(create_lbl.clone())
                            .on_click(move |_, win, cx| {
                                sh.update(cx, |s, cx| s.create_empty_bib_file(cx));
                                n_ent.update(cx, |t, cx| t.dismiss(win, cx));
                            })
                    });
                window.push_notification(notif, cx);
            }
        }
    }

    fn push_citation_toast(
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
            let Ok(imported_raw) = std::fs::read_to_string(&bib_path) else {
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
        let existing_raw = std::fs::read_to_string(&target_bib).unwrap_or_default();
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
                                    if std::fs::write(&target_path, merged).is_ok() {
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

    fn replace_doc_span(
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

    fn remove_doc_line_at(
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

    fn push_image_issue_toast(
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

    fn push_typst_block_toast(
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
                                if let Some(ws) = &mut s.workspace
                                    && let Some(buf) = ws.buffer(&doc)
                                {
                                    let text = buf.text();
                                    let start = span.start().min(text.len());
                                    let end = span.end().min(text.len());
                                    let mut updated = String::with_capacity(text.len() + 8);
                                    updated.push_str(&text[..start]);
                                    updated.push_str(&repl);
                                    updated.push_str(&text[end..]);
                                    s.syncing_editor = true;
                                    for pe in s.pane_editors.values() {
                                        if pe.doc_id.as_ref() == Some(&doc) {
                                            pe.editor.update(cx, |st, cx| {
                                                st.replace_all(updated.clone(), win, cx);
                                            });
                                        }
                                    }
                                    s.syncing_editor = false;
                                }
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

    #[expect(clippy::too_many_lines)]
    pub(crate) fn open_external_conflict_dialog(
        &mut self,
        doc_id: DocumentId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(disk_text) = self.external_conflicts.get(&doc_id).cloned() else {
            return;
        };
        let local_text = self
            .workspace
            .as_ref()
            .and_then(|ws| ws.buffer(&doc_id))
            .map(folio_authoring::workspace::DocumentBuffer::text)
            .unwrap_or_default();

        let shell_entity = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (
                title,
                desc,
                local_title,
                disk_title,
                later_lbl,
                use_disk_lbl,
                use_local_lbl,
            ) = {
                let s = shell_entity.read(cx);
                let fname = Path::new(doc_id.as_str())
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_else(|| doc_id.as_str())
                    .to_owned();
                (
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_TITLE)
                        .with_arg("file", fname)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DESC)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_LOCAL_TITLE)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DISK_TITLE)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_DECIDE_LATER)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_USE_DISK)),
                    s.t(&LocalizedMessage::new(keys::EDITOR_CONFLICT_USE_LOCAL)),
                )
            };

            let local_lines: Vec<String> = local_text.lines().map(str::to_owned).collect();
            let disk_lines: Vec<String> = disk_text.lines().map(str::to_owned).collect();
            let max_lines = local_lines.len().max(disk_lines.len()).min(200);

            let local_col = div()
                .flex_1()
                .min_w_0()
                .v_flex()
                .gap_1p5()
                .p_2p5()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.4))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(local_title),
                )
                .child(
                    div()
                        .id("conflict-local-scroll")
                        .max_h(px(220.0))
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_0p5()
                        .children((0..max_lines).filter_map(|ix| {
                            let l = local_lines.get(ix)?;
                            let differs = disk_lines.get(ix) != Some(l);
                            Some(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .when(differs, |el| el.bg(cx.theme().success.opacity(0.14)))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{}  {l}", ix + 1)),
                            )
                        })),
                );

            let disk_col = div()
                .flex_1()
                .min_w_0()
                .v_flex()
                .gap_1p5()
                .p_2p5()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.4))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(disk_title),
                )
                .child(
                    div()
                        .id("conflict-disk-scroll")
                        .max_h(px(220.0))
                        .overflow_y_scrollbar()
                        .v_flex()
                        .gap_0p5()
                        .children((0..max_lines).filter_map(|ix| {
                            let d = disk_lines.get(ix)?;
                            let differs = local_lines.get(ix) != Some(d);
                            Some(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .when(differs, |el| el.bg(cx.theme().danger.opacity(0.14)))
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("{}  {d}", ix + 1)),
                            )
                        })),
                );

            let sh_disk = shell_entity.clone();
            let doc_disk = doc_id.clone();
            let disk_apply = disk_text.clone();
            let sh_local = shell_entity.clone();
            let doc_local = doc_id.clone();

            dialog
                .title(title)
                .w(px(640.0))
                .child(
                    div()
                        .v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(desc),
                        )
                        .child(
                            div()
                                .w_full()
                                .h_flex()
                                .items_start()
                                .gap_3()
                                .child(local_col)
                                .child(disk_col),
                        ),
                )
                .footer(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("conflict-decide-later")
                                .ghost()
                                .small()
                                .label(later_lbl)
                                .on_click(|_, win, cx| {
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("conflict-use-disk")
                                .outline()
                                .small()
                                .label(use_disk_lbl)
                                .on_click(move |_, win, cx| {
                                    win.close_dialog(cx);
                                    sh_disk.update(cx, |s, cx| {
                                        s.external_conflicts.remove(&doc_disk);
                                        if let Some(ws) = &mut s.workspace {
                                            let _ = ws.reload_buffer_force(&doc_disk);
                                        }
                                        s.syncing_editor = true;
                                        for pe in s.pane_editors.values() {
                                            if pe.doc_id.as_ref() == Some(&doc_disk) {
                                                pe.editor.update(cx, |st, cx| {
                                                    st.set_value(&disk_apply, win, cx);
                                                });
                                            }
                                        }
                                        s.syncing_editor = false;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("conflict-use-local")
                                .primary()
                                .small()
                                .label(use_local_lbl)
                                .on_click(move |_, win, cx| {
                                    win.close_dialog(cx);
                                    sh_local.update(cx, |s, cx| {
                                        s.external_conflicts.remove(&doc_local);
                                        if let Some(ws) = &mut s.workspace {
                                            if let Err(err) = ws.save_document(&doc_local) {
                                                s.pending_save_error_toast =
                                                    Some((doc_local.clone(), err.to_string()));
                                            } else {
                                                s.recent_self_saved
                                                    .insert(doc_local.clone(), Instant::now());
                                                s.status_error = None;
                                            }
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        });
    }

    pub(crate) fn sync_external_changes_on_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.poll_workspace_watcher(cx);
        let reloaded_docs = if let Some(ws) = &mut self.workspace {
            let _ = ws.refresh_index();
            self.file_tree = FileTree::from_workspace(ws);
            ws.reload_all_clean_buffers()
        } else {
            Vec::new()
        };
        self.sync_explorer_tree(cx);
        for doc_id in &reloaded_docs {
            self.pending_editor_reloads.insert(doc_id.clone());
        }
        self.flush_pending_editor_reloads(window, cx);
        if !reloaded_docs.is_empty() {
            for doc_id in &reloaded_docs {
                if self.preview_open {
                    self.refresh_preview_for_doc(doc_id, cx);
                }
            }
            if self.pdf_studio.open || self.doc_viewer_open {
                self.recompile_pdf_studio(cx);
            }
            self.refresh_git_data(cx);
        }
    }

    pub(crate) fn run_project_search(&mut self) {
        let Some(workspace) = &self.workspace else {
            self.search_results.clear();
            return;
        };
        self.search_results = search_workspace(workspace, &self.search_query, 100);
    }

}
