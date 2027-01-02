use crate::agent::panel::AgentChatEntry;
use crate::authoring::file_tree::FileTree;
use crate::shell::FolioShell;
use folio_agent::application::migration::inspect_workspace_structure;
use folio_agent::application::runtime::AgentEvent;
use folio_agent::infrastructure::threads::{ThreadKind, now_epoch_secs};
use gpui_kit::gpui::Context;

impl FolioShell {
    pub(crate) fn poll_agent_events(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(rx) = &self.agent_event_rx else {
            return false;
        };
        let events: Vec<AgentEvent> = rx.try_iter().collect();
        if events.is_empty() {
            if self.agent_panel.running {
                self.agent_panel.pulse_tick = self.agent_panel.pulse_tick.wrapping_add(1);
                cx.notify();
            }
            return self.agent_panel.running || !self.acp_sessions.is_empty();
        }

        let mut finished = false;
        for ev in events {
            match ev {
                AgentEvent::AcpReady {
                    session_id,
                    models,
                    current_model_id,
                    modes,
                    current_mode_id,
                    config_options,
                    tier,
                    capabilities,
                } => {
                    let signed_in_name = {
                        let thread = self.agent_panel.current_thread_mut();
                        let name = if thread.acp_auth_awaiting_session {
                            Some(match &thread.kind {
                                ThreadKind::AcpAgent { name, .. } => name.clone(),
                                _ => thread.title.clone(),
                            })
                        } else {
                            None
                        };
                        thread.acp_connecting = false;
                        thread.acp_auth_prompt = None;
                        thread.acp_auth_expired = false;
                        thread.acp_auth_error = None;
                        thread.acp_auth_awaiting_session = false;
                        thread.acp_trust_prompt = None;
                        thread.acp_session_id = Some(session_id);
                        thread.acp_models = models;
                        thread.acp_current_model = current_model_id;
                        thread.acp_modes = modes;
                        thread.acp_current_mode = current_mode_id;
                        thread.acp_config_options = config_options;
                        thread.acp_tier = tier;
                        thread.acp_capabilities = capabilities;
                        for entry in &mut thread.entries {
                            if let AgentChatEntry::ToolCall { ok, .. } = entry
                                && ok.is_none()
                            {
                                *ok = Some(true);
                            }
                        }
                        name
                    };
                    if let Some(name) = signed_in_name {
                        self.pending_acp_auth_toasts
                            .push_back(crate::agent::panel::AcpAuthToast::SignedIn(name));
                    }
                    self.pending_acp_connect_dialog_id = None;
                    self.agent_panel.running = false;
                    self.persist_active_agent_thread();
                }
                AgentEvent::AcpForked { session_id } => {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.acp_session_id = Some(session_id.clone());
                    thread.entries.push(AgentChatEntry::Assistant {
                        text: format!("Forked into new ACP session `{session_id}`."),
                        model: None,
                    });
                    self.persist_active_agent_thread();
                }
                AgentEvent::AcpPlanUpdated(entries) => {
                    self.agent_panel.current_thread_mut().acp_plan = entries;
                }
                AgentEvent::AcpModeUpdated(mode_id) => {
                    self.agent_panel.current_thread_mut().acp_current_mode = Some(mode_id);
                }
                AgentEvent::AcpConfigOptionsUpdated(opts) => {
                    self.agent_panel.current_thread_mut().acp_config_options = opts;
                }
                AgentEvent::AcpUserDelta(delta) => {
                    let entries = &mut self.agent_panel.current_thread_mut().entries;
                    if let Some(AgentChatEntry::User { text: existing, .. }) = entries.last_mut() {
                        existing.push_str(&delta);
                    } else {
                        entries.push(AgentChatEntry::User {
                            text: delta,
                            files: Vec::new(),
                        });
                    }
                }
                AgentEvent::AcpSessionTitleUpdated(title) => {
                    self.agent_panel.current_thread_mut().title = title;
                }
                AgentEvent::AcpSessionsListed(sessions) => {
                    self.agent_panel.acp_remote_sessions = sessions;
                }
                AgentEvent::AcpAuthRequired {
                    agent_name,
                    methods,
                } => {
                    let preserved = {
                        let thread = self.agent_panel.current_thread_mut();
                        thread.acp_connecting = false;
                        thread.acp_auth_prompt = Some((agent_name, methods));
                        thread.acp_trust_prompt = None;
                        if let Some((saved_prompt, saved_files)) =
                            thread.pending_auth_retry_prompt.take()
                        {
                            thread.acp_auth_expired = true;
                            if matches!(
                                thread.entries.last(),
                                Some(AgentChatEntry::User { text, .. }) if text == &saved_prompt
                            ) {
                                thread.entries.pop();
                            }
                            Some((saved_prompt, saved_files))
                        } else {
                            None
                        }
                    };
                    if let Some(preserved) = preserved {
                        self.pending_restore_agent_prompt = Some(preserved);
                    }
                    let active_acp_id = self.agent_panel.current_thread().and_then(|t| match &t.kind {
                        ThreadKind::AcpAgent { id, .. } => Some(id.clone()),
                        _ => None,
                    });
                    if self.pending_acp_connect_dialog_id.as_deref() == active_acp_id.as_deref()
                        && let Some(id) = self.pending_acp_connect_dialog_id.take()
                        && let Some(reg_agent) = self
                            .agent_panel
                            .acp_registry
                            .iter()
                            .find(|a| a.id == id)
                            .cloned()
                    {
                        self.pending_acp_login_dialog = Some(reg_agent);
                    }
                    self.agent_panel.running = false;
                }
                AgentEvent::AcpAuthFailed {
                    agent_name,
                    methods,
                    reason,
                } => {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.acp_connecting = false;
                    thread.acp_auth_awaiting_session = false;
                    thread.acp_auth_prompt = Some((agent_name.clone(), methods));
                    thread.acp_auth_error = Some(reason.clone());
                    self.agent_panel.running = false;
                    self.pending_acp_auth_toasts.push_back(
                        crate::agent::panel::AcpAuthToast::FailedOrCancelled {
                            agent_name,
                            reason,
                        },
                    );
                }
                AgentEvent::AcpLoggedOut { agent_name } => {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.acp_auth_awaiting_session = false;
                    thread.acp_auth_expired = false;
                    thread.acp_auth_error = None;
                    self.pending_acp_auth_toasts
                        .push_back(crate::agent::panel::AcpAuthToast::LoggedOut(agent_name));
                }
                AgentEvent::ProviderAuthOrBalanceError {
                    provider_name,
                    kind,
                    reason,
                } => {
                    if kind == folio_agent::infrastructure::provider::ProviderErrorKind::InvalidKey {
                        let pid = self.config.agent.provider.clone();
                        self.provider_key_errors.insert(pid, reason.clone());
                    }
                    let preserved = {
                        let thread = self.agent_panel.current_thread_mut();
                        thread.provider_balance_error = Some((provider_name, reason));
                        if let Some((saved_prompt, saved_files)) =
                            thread.pending_provider_retry_prompt.take()
                        {
                            if matches!(
                                thread.entries.last(),
                                Some(AgentChatEntry::User { text, .. }) if text == &saved_prompt
                            ) {
                                thread.entries.pop();
                            }
                            Some((saved_prompt, saved_files))
                        } else {
                            None
                        }
                    };
                    if let Some(preserved) = preserved {
                        self.pending_restore_agent_prompt = Some(preserved);
                    }
                    self.agent_panel.running = false;
                    finished = true;
                }
                AgentEvent::LocalModelNoTools { model } => {
                    self.local_model_no_tools = Some(model.clone());
                    let title = self
                        .t(
                            &folio_settings::i18n::LocalizedMessage::new(
                                folio_settings::i18n::locales::keys::LOCAL_NO_TOOLS_TITLE,
                            )
                            .with_arg("model", model),
                        )
                        .to_string();
                    let desc = self
                        .t(&folio_settings::i18n::LocalizedMessage::new(
                            folio_settings::i18n::locales::keys::LOCAL_NO_TOOLS_DESC,
                        ))
                        .to_string();
                    self.pending_provider_toasts.push_back((false, title, desc));
                }
                AgentEvent::AcpWorkspaceTrustRequired {
                    agent_name,
                    workspace_path,
                } => {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.acp_connecting = false;
                    thread.acp_auth_prompt = None;
                    thread.acp_trust_prompt = Some((agent_name, workspace_path));
                    self.agent_panel.running = false;
                }
                AgentEvent::AssistantDelta(delta) => {
                    let current_model = self.active_assistant_model_label();
                    let entries = &mut self.agent_panel.current_thread_mut().entries;
                    if let Some(AgentChatEntry::Assistant { text: existing, .. }) =
                        entries.last_mut()
                    {
                        existing.push_str(&delta);
                    } else {
                        entries.push(AgentChatEntry::Assistant {
                            text: delta,
                            model: Some(current_model),
                        });
                    }
                }
                AgentEvent::ThoughtDelta(delta) => {
                    let entries = &mut self.agent_panel.current_thread_mut().entries;
                    if let Some(AgentChatEntry::Thought { text, .. }) = entries.last_mut() {
                        text.push_str(&delta);
                    } else {
                        entries.push(AgentChatEntry::Thought {
                            text: delta,
                            collapsed: true,
                        });
                    }
                }
                AgentEvent::AcpCommandsUpdated(cmds) => {
                    self.agent_panel.current_thread_mut().acp_commands = cmds;
                }
                AgentEvent::TokenUsage {
                    input_tokens,
                    output_tokens,
                } => {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.input_tokens = thread.input_tokens.saturating_add(input_tokens);
                    thread.output_tokens = thread.output_tokens.saturating_add(output_tokens);
                }
                AgentEvent::ToolStarted { id, name, summary } => {
                    self.agent_panel
                        .current_thread_mut()
                        .entries
                        .push(AgentChatEntry::ToolCall {
                            id,
                            name,
                            summary,
                            ok: None,
                            output: String::new(),
                            expanded: false,
                            diff: None,
                        });
                }
                AgentEvent::ToolFinished {
                    id,
                    ok,
                    output,
                    file_diff,
                    ..
                } => {
                    self.agent_panel.pending_permission = None;
                    for entry in self
                        .agent_panel
                        .current_thread_mut()
                        .entries
                        .iter_mut()
                        .rev()
                    {
                        if let AgentChatEntry::ToolCall {
                            id: cid,
                            ok: cok,
                            output: cout,
                            diff: cdiff,
                            ..
                        } = entry
                            && cid == &id
                        {
                            *cok = Some(ok);
                            *cout = output;
                            *cdiff = file_diff;
                            break;
                        }
                    }
                }
                AgentEvent::PermissionRequired { id, command } => {
                    self.agent_panel.pending_permission = Some((id, command));
                }
                AgentEvent::CheckpointUpdated(cp) => {
                    self.agent_panel.current_thread_mut().checkpoint = Some(cp);
                }
                AgentEvent::TurnFinished => {
                    let worked = self
                        .agent_panel
                        .turn_started_epoch
                        .map(|s| now_epoch_secs().saturating_sub(s));
                    let is_local = self.config.agent.provider
                        == folio_agent::infrastructure::provider::AgentProviderKind::Ollama.id();
                    let thread = self.agent_panel.current_thread_mut();
                    thread.last_worked_secs = worked;
                    thread.pending_auth_retry_prompt = None;
                    thread.pending_provider_retry_prompt = None;
                    thread.provider_balance_error = None;
                    if is_local && matches!(thread.kind, ThreadKind::FolioAgent) {
                        thread.local_processed = true;
                    }
                    for entry in &mut thread.entries {
                        if let AgentChatEntry::ToolCall { ok, .. } = entry
                            && ok.is_none()
                        {
                            *ok = Some(true);
                        }
                    }
                    self.agent_panel.running = false;
                    self.agent_panel.turn_started_epoch = None;
                    self.agent_panel.pending_permission = None;
                    finished = true;
                }
                AgentEvent::Error(err) => {
                    self.agent_panel.running = false;
                    self.agent_panel.turn_started_epoch = None;
                    self.agent_panel.pending_permission = None;
                    let thread = self.agent_panel.current_thread_mut();
                    thread.acp_connecting = false;
                    thread.entries.push(AgentChatEntry::Error(err));
                    finished = true;
                }
            }
        }

        if finished && let Some(ws) = &mut self.workspace {
            let _ = ws.refresh_index();
            self.file_tree = FileTree::from_workspace(ws);
            let report = inspect_workspace_structure(ws.root());
            if report.is_folio_compliant {
                self.migration_banner_visible = false;
            }
            self.sync_explorer_tree(cx);
            self.refresh_git_data(cx);
            self.persist_active_agent_thread();
        }

        cx.notify();
        let acp_active = !self.acp_sessions.is_empty();
        !finished || acp_active
    }

    /// Resolves the display label of the currently active model/agent for stamping
    /// newly created assistant messages so switching models never rewrites past replies.
    pub(crate) fn active_assistant_model_label(&self) -> String {
        if let Some(t) = self.agent_panel.current_thread()
            && let ThreadKind::AcpAgent { name, .. } = &t.kind
        {
            let from_cfg = t
                .acp_config_options
                .iter()
                .find(|o| o.id == "model" || o.category.as_deref() == Some("model"))
                .and_then(|o| {
                    o.options
                        .iter()
                        .find(|v| v.value == o.current_value)
                        .map(|v| v.name.clone())
                });
            let from_list = t.acp_current_model.as_deref().and_then(|cur| {
                t.acp_models
                    .iter()
                    .find(|m| m.model_id == cur)
                    .map(|m| m.name.clone())
            });
            return from_cfg
                .or(from_list)
                .or_else(|| t.acp_current_model.clone())
                .unwrap_or_else(|| name.clone());
        }
        let provider =
            folio_agent::infrastructure::provider::AgentProviderKind::from_id(
                &self.config.agent.provider,
            );
        if self.config.agent.model.trim().is_empty() {
            provider.default_model().to_owned()
        } else {
            self.config.agent.model.clone()
        }
    }
}
