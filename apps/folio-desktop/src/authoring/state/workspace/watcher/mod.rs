//! Presentation/application state for the Authoring bounded context.

mod bibtex;
mod conflicts;
mod diagnostics;

use crate::authoring::file_tree::FileTree;
use crate::authoring::project_search::search_workspace;
use crate::shell::FolioShell;
use folio_agent::application::migration::inspect_workspace_structure;
use folio_authoring::typst::{inspect_style_typ, parse_style_typ};
use folio_authoring::workspace::WorkspaceEvent;
use folio_kernel::DocumentId;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::gpui::{Context, Window};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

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
                    && let Some(disk_text) =
                        folio_authoring::workspace::read_workspace_doc_text(ws.root(), rel)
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
                    if self.pdf_studio.open || self.doc_viewer.open {
                        pdf_needs_recompile = true;
                        if self.pdf_studio.style_template.as_deref() == Some(rel.as_path()) {
                            let style_src = ws
                                .buffer(&DocumentId::from_path(rel))
                                .map(folio_authoring::workspace::DocumentBuffer::text)
                                .or_else(|| {
                                    folio_authoring::workspace::read_workspace_doc_text(
                                        ws.root(),
                                        rel,
                                    )
                                });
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
        let Some(content) = folio_authoring::workspace::read_workspace_doc_text(ws_root, rel)
        else {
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

        self.flush_agent_and_provider_notifications(window, cx);

        if let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) {
            let bib_exists = ws_root.join("references.bib").exists();
            if bib_exists {
                self.bibliography.backup_prompted = false;
            } else if Self::has_bib_backup(&ws_root) && !self.bibliography.backup_prompted {
                self.bibliography.backup_prompted = true;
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
            if self.pdf_studio.open || self.doc_viewer.open {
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
