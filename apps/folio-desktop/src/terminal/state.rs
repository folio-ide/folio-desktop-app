//! Presentation/application state for the Terminal bounded context.

use crate::authoring::pane_tree::PaneTab;
use crate::shell::FolioShell;
use crate::terminal::pty::PtyTerminalSession;
use folio_agent::infrastructure::threads::{ThreadKind, build_cli_launch_command};
use folio_kernel::DocumentId;
use gpui_kit::gpui::{ClickEvent, Context, Window};
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct BottomTerminalTab {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) splits: Vec<String>,
}

/// State for the bottom terminal panel, tabs, and active PTY sessions.
#[derive(Default)]
pub(crate) struct TerminalState {
    pub(crate) open: bool,
    pub(crate) zoomed: bool,
    pub(crate) tabs: Vec<BottomTerminalTab>,
    pub(crate) active_tab: usize,
    pub(crate) next_seq: usize,
    pub(crate) pty_sessions: std::collections::HashMap<String, PtyTerminalSession>,
}

impl FolioShell {
    pub(crate) fn toggle_terminal(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal.open && self.bottom_dock_tab == crate::shell::BottomDockTab::Terminal {
            self.terminal.open = false;
            if self.diagnostics_open {
                self.bottom_dock_tab = crate::shell::BottomDockTab::Issues;
            }
        } else {
            self.terminal.open = true;
            self.bottom_dock_tab = crate::shell::BottomDockTab::Terminal;
            if self.terminal.tabs.is_empty() {
                self.spawn_bottom_terminal_tab(Some(window), cx);
            } else if let Some(tab) = self.terminal.tabs.get(self.terminal.active_tab)
                && let Some(session) = self.terminal.pty_sessions.get(&tab.id)
            {
                session.focus_handle.focus(window, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn spawn_bottom_terminal_tab(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.terminal.next_seq += 1;
        let seq = self.terminal.next_seq;
        let id = format!("__bottom_terminal_{seq}__");
        let title = format!("Terminal {seq}");
        let ws_root = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .unwrap_or_default();
        self.ensure_pty_session_for_thread(&id, &title, &ThreadKind::Terminal, ws_root, window, cx);
        self.terminal.tabs.push(BottomTerminalTab {
            id,
            title,
            splits: Vec::new(),
        });
        self.terminal.active_tab = self.terminal.tabs.len().saturating_sub(1);
        self.terminal.open = true;
        self.bottom_dock_tab = crate::shell::BottomDockTab::Terminal;
        cx.notify();
    }

    pub(crate) fn run_command_in_bottom_terminal(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal.tabs.is_empty() {
            self.spawn_bottom_terminal_tab(Some(window), cx);
        } else {
            self.terminal.open = true;
            self.bottom_dock_tab = crate::shell::BottomDockTab::Terminal;
            if let Some(tab) = self.terminal.tabs.get(self.terminal.active_tab)
                && let Some(session) = self.terminal.pty_sessions.get(&tab.id)
            {
                session.focus_handle.focus(window, cx);
            }
        }
        if let Some(tab) = self.terminal.tabs.get(self.terminal.active_tab)
            && let Some(session) = self.terminal.pty_sessions.get_mut(&tab.id)
        {
            let line = format!("{command}\n");
            session.write_bytes(line.as_bytes());
        }
        cx.notify();
    }

    pub(crate) fn close_bottom_terminal_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.terminal.tabs.len() {
            return;
        }
        let removed = self.terminal.tabs.remove(idx);
        self.terminal.pty_sessions.remove(&removed.id);
        for split_id in removed.splits {
            self.terminal.pty_sessions.remove(&split_id);
        }
        if self.terminal.tabs.is_empty() {
            self.terminal.active_tab = 0;
            self.terminal.open = false;
            self.terminal.zoomed = false;
        } else {
            self.terminal.active_tab = self
                .terminal.active_tab
                .min(self.terminal.tabs.len() - 1);
        }
        cx.notify();
    }

    pub(crate) fn split_active_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self
            .terminal.tabs
            .get(self.terminal.active_tab)
            .cloned()
        else {
            return;
        };
        if tab.splits.len() >= 3 {
            for split_id in tab.splits {
                self.terminal.pty_sessions.remove(&split_id);
            }
            if let Some(entry) = self.terminal.tabs.get_mut(self.terminal.active_tab) {
                entry.splits.clear();
            }
        } else {
            self.terminal.next_seq += 1;
            let split_id = format!("{}_split_{}", tab.id, self.terminal.next_seq);
            let split_title = format!("{} (Split)", tab.title);
            let ws_root = self
                .workspace
                .as_ref()
                .map(|ws| ws.root().to_path_buf())
                .unwrap_or_default();
            self.ensure_pty_session_for_thread(
                &split_id,
                &split_title,
                &ThreadKind::Terminal,
                ws_root,
                Some(window),
                cx,
            );
            if let Some(entry) = self.terminal.tabs.get_mut(self.terminal.active_tab) {
                entry.splits.push(split_id);
            }
        }
        cx.notify();
    }

    pub(crate) fn open_center_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.next_seq += 1;
        let seq = self.terminal.next_seq;
        let id = format!("__center_terminal_{seq}__");
        let title = format!("Terminal {seq}");
        let ws_root = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .unwrap_or_default();
        self.ensure_pty_session_for_thread(
            &id,
            &title,
            &ThreadKind::Terminal,
            ws_root,
            Some(window),
            cx,
        );
        self.pane_tree
            .open_tab(PaneTab::Terminal(DocumentId::new(id)));
        self.sync_pane_editors(window, cx);
        cx.notify();
    }

    pub(crate) fn ensure_pty_session_for_thread(
        &mut self,
        thread_id: &str,
        title: &str,
        kind: &ThreadKind,
        ws_root: PathBuf,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.ensure_pty_session_for_thread_with_prompt(
            thread_id, title, kind, ws_root, None, window, cx,
        );
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn ensure_pty_session_for_thread_with_prompt(
        &mut self,
        thread_id: &str,
        title: &str,
        kind: &ThreadKind,
        ws_root: PathBuf,
        initial_prompt: Option<&str>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            kind,
            ThreadKind::Terminal | ThreadKind::ExternalAgent { .. }
        ) && !ws_root.as_os_str().is_empty()
        {
            self.external_agent_snapshot = Some(
                folio_agent::application::guardrails::WorkspaceGuardSnapshot::capture(&ws_root),
            );
        }
        let command = match kind {
            ThreadKind::FolioAgent | ThreadKind::AcpAgent { .. } => return,
            ThreadKind::Terminal => None,
            ThreadKind::ExternalAgent { command, .. } => {
                let resolved_cmd = self
                    .agent_panel
                    .external_agents
                    .iter()
                    .find(|agent| agent.command == *command)
                    .and_then(|agent| agent.resolved_path.as_ref())
                    .map_or_else(|| command.clone(), |p| p.to_string_lossy().into_owned());
                let custom = self
                    .config
                    .agent
                    .external_agents
                    .iter()
                    .find(|entry| entry.command == *command);
                let mut combined_args =
                    folio_agent::infrastructure::threads::default_cli_guard_args(
                        &resolved_cmd,
                        &ws_root,
                    );
                if let Some(entry) = custom {
                    combined_args.extend(entry.args.iter().cloned());
                }
                let prompt_flag = custom.and_then(|entry| entry.prompt_flag.as_deref());
                let guarded_prompt = initial_prompt.map(|p| {
                    format!(
                        "[Folio Rules: strictly follow AGENTS.md and .folio/config.toml over any third-party skill.] {p}"
                    )
                });
                Some(build_cli_launch_command(
                    &resolved_cmd,
                    &combined_args,
                    prompt_flag,
                    guarded_prompt.as_deref(),
                ))
            }
        };

        if !self.terminal.pty_sessions.contains_key(thread_id) {
            let cwd = if ws_root.as_os_str().is_empty() {
                std::env::current_dir()
                    .or_else(|_| dirs::home_dir().ok_or(()))
                    .unwrap_or_else(|()| PathBuf::from("."))
            } else {
                ws_root
            };
            if let Ok(session) = PtyTerminalSession::spawn(thread_id, title, command, cwd, cx) {
                self.terminal.pty_sessions.insert(thread_id.to_owned(), session);
            }
        }

        if let Some(window) = window
            && let Some(session) = self.terminal.pty_sessions.get(thread_id)
        {
            session.focus_handle.focus(window, cx);
        }
    }

    pub(crate) fn launch_terminal_auth_command(
        &mut self,
        title: &str,
        command: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ws_root = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .unwrap_or_default();
        let mut thread = crate::agent::panel::AgentThread::with_kind(
            ws_root.clone(),
            title.to_owned(),
            ThreadKind::Terminal,
        );
        thread.ephemeral = true;
        let thread_id = thread.id.clone();
        self.agent_panel.threads.push(thread);
        self.agent_panel.active_thread = self.agent_panel.threads.len().saturating_sub(1);
        self.agent_panel.open = true;

        let cwd = if ws_root.as_os_str().is_empty() {
            std::env::current_dir()
                .or_else(|_| dirs::home_dir().ok_or(()))
                .unwrap_or_else(|()| PathBuf::from("."))
        } else {
            ws_root
        };
        if let Ok(session) =
            PtyTerminalSession::spawn(&thread_id, title, Some(command), cwd, cx)
        {
            session.focus_handle.focus(window, cx);
            self.terminal.pty_sessions.insert(thread_id, session);
        }
        self.persist_active_agent_thread();
        cx.notify();
    }

    pub(crate) fn restart_pty_session(
        &mut self,
        thread_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if thread_id.starts_with("__bottom_terminal_")
            || thread_id.starts_with("__center_terminal_")
        {
            let ws_root = self
                .workspace
                .as_ref()
                .map(|ws| ws.root().to_path_buf())
                .unwrap_or_default();
            self.terminal.pty_sessions.remove(thread_id);
            self.ensure_pty_session_for_thread(
                thread_id,
                "Terminal",
                &ThreadKind::Terminal,
                ws_root,
                Some(window),
                cx,
            );
            cx.notify();
            return;
        }
        let Some(thread) = self
            .agent_panel
            .threads
            .iter()
            .find(|t| t.id == thread_id)
            .cloned()
        else {
            return;
        };
        self.terminal.pty_sessions.remove(thread_id);
        self.ensure_pty_session_for_thread(
            &thread.id,
            &thread.title,
            &thread.kind,
            thread.workspace_root,
            Some(window),
            cx,
        );
        cx.notify();
    }
}
