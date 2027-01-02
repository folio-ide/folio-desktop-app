//! Prompt dispatch, ACP session spawning, and agent event polling.

mod events;

use crate::agent::panel::AgentChatEntry;
use crate::shell::FolioShell;
use folio_agent::application::runtime::{AgentTurnRequest, run_agent_turn};
use folio_agent::infrastructure::acp::{AcpSessionHandle, AcpSessionOptions};
use folio_agent::infrastructure::threads::{ThreadKind, now_epoch_secs};
use folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command;
use gpui_kit::gpui::{Context, Window};
use std::path::PathBuf;
use std::sync::Arc;

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn send_agent_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_panel.running {
            return;
        }
        let prompt = self.agent_prompt_input.read(cx).value().trim().to_owned();
        if prompt.is_empty() && self.agent_panel.attached_files.is_empty() {
            return;
        }
        if let Some(player) = self.voice_player.take() {
            player.stop();
        }
        self.agent_panel.playing_audio_path = None;
        let ws_root = self.workspace.as_ref().map_or_else(
            || std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            |ws| ws.root().to_path_buf(),
        );

        self.agent_prompt_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        self.agent_panel.mention_query = None;
        self.agent_panel.slash_query = None;

        if let Some(cmd_name) = prompt.strip_prefix('/')
            && !cmd_name.contains(char::is_whitespace)
            && self.try_handle_local_slash_command(cmd_name, window, cx)
        {
            return;
        }

        let attached_files = std::mem::take(&mut self.agent_panel.attached_files);
        let active_skill = self.agent_panel.active_skill.as_ref().and_then(|name| {
            self.agent_panel
                .skills
                .iter()
                .find(|s| &s.name == name)
                .cloned()
        });

        let prior_messages: Vec<(bool, String)> = self
            .agent_panel
            .current_thread()
            .map(|t| {
                t.entries
                    .iter()
                    .filter_map(|e| match e {
                        AgentChatEntry::User { text, .. } => Some((true, text.clone())),
                        AgentChatEntry::Assistant { text, .. } => Some((false, text.clone())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        {
            let thread = self.agent_panel.current_thread_mut();
            if thread.entries.is_empty() {
                let short: String = prompt.chars().take(34).collect();
                thread.title = short;
            }
            thread.entries.push(AgentChatEntry::User {
                text: prompt.clone(),
                files: attached_files.clone(),
            });
        }

        let thread_kind = self
            .agent_panel
            .current_thread()
            .map(|t| t.kind.clone())
            .unwrap_or_default();

        if let ThreadKind::AcpAgent { id, name } = &thread_kind {
            let thread_id = self
                .agent_panel
                .current_thread()
                .map(|t| t.id.clone())
                .unwrap_or_default();
            {
                let thread = self.agent_panel.current_thread_mut();
                thread.pending_auth_retry_prompt =
                    Some((prompt.clone(), attached_files.clone()));
                thread.acp_auth_expired = false;
                thread.acp_auth_error = None;
            }
            self.ensure_acp_session_for_thread(&thread_id, id, name, ws_root, cx);
            if let Some(session) = self.acp_sessions.get(&thread_id) {
                self.agent_panel.running = true;
                self.agent_panel.pulse_tick = 0;
                self.agent_panel.turn_started_epoch = Some(now_epoch_secs());
                self.agent_cancel = Some(Arc::clone(&session.cancelled));
                session.send_prompt_with_attachments(prompt, attached_files);
            }
            cx.notify();
            return;
        }

        if !matches!(thread_kind, ThreadKind::FolioAgent) {
            return;
        }

        {
            let thread = self.agent_panel.current_thread_mut();
            thread.pending_provider_retry_prompt = Some((prompt.clone(), attached_files.clone()));
            thread.provider_balance_error = None;
        }

        let extra_context = self.build_agent_extra_context(cx);
        self.agent_panel.attach_diagnostics = false;
        self.agent_panel.attach_selection = false;
        self.agent_panel.attach_git = false;
        self.agent_panel.model_picker_open = false;

        let req = AgentTurnRequest {
            workspace_root: ws_root,
            provider: self.resolve_agent_provider_config(),
            mode: self.agent_panel.mode,
            prior_messages,
            prompt,
            attached_files,
            extra_context,
            active_skill,
            available_skills: self.agent_panel.skills.clone(),
            app_bridge: self
                .app_mcp
                .as_ref()
                .filter(|_| self.config.agent.app_control_enabled)
                .map(|h| h.bridge.clone()),
        };

        let (event_tx, event_rx) = std::sync::mpsc::channel();
        let (perm_tx, perm_rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.agent_event_rx = Some(event_rx);
        self.agent_perm_tx = Some(perm_tx);
        self.agent_cancel = Some(Arc::clone(&cancel));
        self.agent_panel.running = true;
        self.agent_panel.pulse_tick = 0;
        self.agent_panel.turn_started_epoch = Some(now_epoch_secs());

        std::thread::spawn(move || {
            run_agent_turn(&req, &event_tx, &perm_rx, &cancel);
        });

        self.agent_poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let keep_going = this.update(cx, Self::poll_agent_events).unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
        cx.notify();
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn ensure_acp_session_for_thread(
        &mut self,
        thread_id: &str,
        agent_id: &str,
        agent_name: &str,
        ws_root: PathBuf,
        cx: &mut Context<Self>,
    ) {
        if self.acp_sessions.contains_key(thread_id) {
            return;
        }
        if !ws_root.as_os_str().is_empty() {
            self.external_agent_snapshot = Some(
                folio_agent::application::guardrails::WorkspaceGuardSnapshot::capture(&ws_root),
            );
        }
        let Some(agent) = self
            .agent_panel
            .acp_registry
            .iter()
            .find(|a| a.id == agent_id)
            .cloned()
        else {
            self.agent_panel
                .current_thread_mut()
                .entries
                .push(AgentChatEntry::Error(format!(
                    "ACP agent '{agent_id}' not found in registry."
                )));
            return;
        };
        let Some(cmd) = resolve_installed_acp_command(&agent) else {
            self.agent_panel
                .current_thread_mut()
                .entries
                .push(AgentChatEntry::Error(format!(
                    "ACP agent '{}' is not installed. Install it in Settings → Agent.",
                    agent.name
                )));
            return;
        };

        let cwd = if ws_root.as_os_str().is_empty() {
            std::env::current_dir()
                .or_else(|_| dirs::home_dir().ok_or(()))
                .unwrap_or_else(|()| PathBuf::from("."))
        } else {
            ws_root
        };

        let resume_session_id = self
            .agent_panel
            .threads
            .iter_mut()
            .find(|t| t.id == thread_id)
            .and_then(|thread| {
                thread.acp_connecting = true;
                thread.acp_auth_prompt = None;
                thread.acp_session_id.clone()
            });

        let (event_tx, event_rx) = std::sync::mpsc::channel();
        let (perm_tx, perm_rx) = std::sync::mpsc::channel();
        self.agent_event_rx = Some(event_rx);
        self.agent_perm_tx = Some(perm_tx);

        let mut mcp_servers: Vec<serde_json::Value> = if self.is_workspace_trusted(&cwd) {
            self.config
                .agent
                .mcp_servers
                .iter()
                .filter_map(|srv| {
                    if let Some(url) = &srv.url {
                        Some(serde_json::json!({
                            "type": "http",
                            "name": srv.name,
                            "url": url,
                            "headers": []
                        }))
                    } else {
                        srv.command.as_ref().map(|cmd| {
                            serde_json::json!({
                                "name": srv.name,
                                "command": cmd,
                                "args": srv.args,
                                "env": []
                            })
                        })
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        if self.config.agent.app_control_enabled
            && let Some(app_mcp) = &self.app_mcp
        {
            mcp_servers.push(serde_json::json!({
                "type": "http",
                "name": "folio-app",
                "url": app_mcp.url,
                "headers": [],
            }));
        }
        let additional_directories: Vec<PathBuf> = self
            .config
            .agent
            .additional_directories
            .iter()
            .map(PathBuf::from)
            .collect();
        let options = AcpSessionOptions {
            resume_session_id,
            system_prompt_append: Some(
                "You are running inside Folio IDE. Respect the Folio workspace layout (src/, assets/, typst/, templates/, folio.toml) and verify Typst builds when editing .typ files."
                    .to_owned(),
            ),
            additional_directories,
            mcp_servers,
            auto_review: self.config.agent.auto_review,
        };
        let handle =
            AcpSessionHandle::spawn_with_options(cmd, &cwd, agent_name, options, event_tx, perm_rx);
        self.agent_cancel = Some(Arc::clone(&handle.cancelled));
        self.acp_sessions.insert(thread_id.to_owned(), handle);

        self.agent_poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let keep_going = this.update(cx, Self::poll_agent_events).unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

}
