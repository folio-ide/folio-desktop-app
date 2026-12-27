//! Presentation/application state for the Authoring bounded context.

mod manifest_sync;
mod notifications;
mod operations;

use crate::authoring::file_tree::FileTree;
use crate::shell::{FolioShell, SidebarMode};
use folio_authoring::workspace::WorkspaceError;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::{ClickEvent, Context, Focusable as _, Window};
use manifest_sync::{sync_manifest_on_create, sync_manifest_on_rename};
use std::path::Path;

impl FolioShell {
    pub(crate) fn show_search(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_open && self.sidebar_mode == SidebarMode::Search {
            self.sidebar_open = false;
        } else {
            let placeholder = self.t(&LocalizedMessage::new(keys::SEARCH_PLACEHOLDER));
            self.sidebar_open = true;
            self.sidebar_mode = SidebarMode::Search;
            self.search_input.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx);
                state.focus_handle(cx).focus(window, cx);
            });
            self.run_project_search();
        }
        cx.notify();
    }

    pub(crate) fn sync_explorer_tree(&mut self, cx: &mut Context<Self>) {
        let items = self.file_tree.to_tree_items(&self.expanded_dirs);
        self.explorer_tree.update(cx, |tree, cx| {
            tree.set_items(items, cx);
        });
    }

    pub(crate) fn show_explorer(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_open && self.sidebar_mode == SidebarMode::Explorer {
            self.sidebar_open = false;
        } else {
            self.sidebar_open = true;
            self.sidebar_mode = SidebarMode::Explorer;
        }
        cx.notify();
    }

    pub(crate) fn collapse_all_explorer_dirs(&mut self, cx: &mut Context<Self>) {
        self.expanded_dirs.clear();
        self.sync_explorer_tree(cx);
        cx.notify();
    }

    pub(crate) fn open_explorer_prompt(
        &mut self,
        kind: crate::shell::ExplorerPromptKind,
        initial: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.explorer_context_menu = None;
        self.sidebar_open = true;
        self.sidebar_mode = SidebarMode::Explorer;
        if let crate::shell::ExplorerPromptKind::NewFile { parent_dir }
        | crate::shell::ExplorerPromptKind::NewFolder { parent_dir } = &kind
            && !parent_dir.as_os_str().is_empty()
        {
            self.expanded_dirs.insert(parent_dir.clone());
        }
        self.explorer_prompt = Some(kind);
        self.explorer_input.update(cx, |state, cx| {
            state.set_placeholder(placeholder.to_owned(), window, cx);
            state.set_value(initial.to_owned(), window, cx);
            state.focus_handle(cx).focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn cancel_explorer_prompt(&mut self, cx: &mut Context<Self>) {
        self.explorer_prompt = None;
        cx.notify();
    }

    pub(super) fn close_tabs_matching_path(
        &mut self,
        rel_path: &Path,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pane_tree.close_tabs_for_path(rel_path, is_dir);
        self.sync_pane_editors(window, cx);
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn confirm_explorer_prompt(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(prompt) = self.explorer_prompt.clone() else {
            return;
        };
        let raw_name = self.explorer_input.read(cx).value().trim().to_owned();
        let Some(ws) = &mut self.workspace else {
            return;
        };

        match prompt {
            crate::shell::ExplorerPromptKind::NewFile { parent_dir } => {
                if raw_name.is_empty() {
                    return;
                }
                let rel = if parent_dir.as_os_str().is_empty() {
                    std::path::PathBuf::from(&raw_name)
                } else {
                    parent_dir.join(&raw_name)
                };
                match ws.create_file(&rel) {
                    Ok(_) => {
                        let ws_root = ws.root().to_path_buf();
                        let rel_str = rel.to_string_lossy().replace('\\', "/");
                        let manual_added = sync_manifest_on_create(&ws_root, &rel_str);
                        self.file_tree = FileTree::from_workspace(ws);
                        self.explorer_prompt = None;
                        self.status_error = None;
                        self.sync_explorer_tree(cx);
                        self.reload_project_order_items();
                        self.prepare_pdf_bundle_state();
                        self.expand_ancestors_of(&rel);
                        self.open_document_path(&rel, window, cx);
                        self.refresh_git_data(cx);
                        if let Some((file_name, folder_name)) = manual_added {
                            self.notify_manual_order_added(&file_name, &folder_name, window, cx);
                        }
                    }
                    Err(err) => {
                        let err_msg = err.to_string();
                        let is_dup = is_already_exists_error(&err);
                        self.status_error = Some(err_msg);
                        if is_dup {
                            self.notify_duplicate_name(&raw_name, window, cx);
                        }
                    }
                }
            }
            crate::shell::ExplorerPromptKind::NewFolder { parent_dir } => {
                if raw_name.is_empty() {
                    return;
                }
                let rel = if parent_dir.as_os_str().is_empty() {
                    std::path::PathBuf::from(&raw_name)
                } else {
                    parent_dir.join(&raw_name)
                };
                match ws.create_dir(&rel) {
                    Ok(()) => {
                        self.file_tree = FileTree::from_workspace(ws);
                        self.explorer_prompt = None;
                        self.status_error = None;
                        self.sync_explorer_tree(cx);
                        self.expand_ancestors_of(&rel);
                        self.expanded_dirs.insert(rel);
                        self.refresh_git_data(cx);
                    }
                    Err(err) => {
                        let err_msg = err.to_string();
                        let is_dup = is_already_exists_error(&err);
                        self.status_error = Some(err_msg);
                        if is_dup {
                            self.notify_duplicate_name(&raw_name, window, cx);
                        }
                    }
                }
            }
            crate::shell::ExplorerPromptKind::Rename { target, is_dir } => {
                if raw_name.is_empty() {
                    return;
                }
                let new_rel = match target.parent() {
                    Some(p) if !p.as_os_str().is_empty() => p.join(&raw_name),
                    _ => std::path::PathBuf::from(&raw_name),
                };
                if new_rel == target {
                    self.explorer_prompt = None;
                    cx.notify();
                    return;
                }
                match ws.rename_path(&target, &new_rel) {
                    Ok(()) => {
                        let ws_root = ws.root().to_path_buf();
                        sync_manifest_on_rename(&ws_root, &target, &new_rel, is_dir);
                        self.file_tree = FileTree::from_workspace(ws);
                        self.explorer_prompt = None;
                        self.status_error = None;
                        self.sync_explorer_tree(cx);
                        self.reload_project_order_items();
                        self.prepare_pdf_bundle_state();
                        self.close_tabs_matching_path(&target, is_dir, window, cx);
                        if !is_dir {
                            self.open_document_path(&new_rel, window, cx);
                        }
                        self.refresh_git_data(cx);
                    }
                    Err(err) => {
                        let err_msg = err.to_string();
                        let is_dup = is_already_exists_error(&err);
                        self.status_error = Some(err_msg);
                        if is_dup {
                            self.notify_duplicate_name(&raw_name, window, cx);
                        }
                    }
                }
            }
        }
        cx.notify();
    }
}

pub(super) fn is_already_exists_error(err: &WorkspaceError) -> bool {
    matches!(
        err,
        WorkspaceError::Io(io_err) if io_err.kind() == std::io::ErrorKind::AlreadyExists
    )
}
