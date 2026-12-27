//! Presentation/application state for the Agent bounded context.

use crate::shell::FolioShell;
use folio_agent::infrastructure::provider::{
    AgentProviderKind, LocalRunnerStatus, ProviderErrorKind, ProviderRequestConfig,
    check_local_model_supports_tools, probe_local_runner, validate_provider_api_key,
};
use folio_extensions::infrastructure::acp_registry::{
    AcpCompatibility, AcpInstallProgress, AcpRegistryAgent, acp_agent_installed_size_bytes,
    cache_acp_registry_icons, fetch_acp_registry, fetch_antigravity_usage,
    inspect_acp_install_requirements, install_acp_agent_with_progress_and_cancel,
    installed_acp_version, remove_acp_agent, resolve_installed_acp_command,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use std::collections::BTreeSet;

impl FolioShell {
    pub(crate) fn configured_agent_providers(&self) -> Vec<AgentProviderKind> {
        let has_env = |kind: AgentProviderKind| -> bool {
            kind.env_var_name()
                .and_then(|v| std::env::var(v).ok())
                .is_some_and(|s| !s.trim().is_empty())
        };
        let mut out = Vec::new();
        if self
            .config
            .agent
            .gemini_api_key
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || has_env(AgentProviderKind::Gemini)
        {
            out.push(AgentProviderKind::Gemini);
        }
        if self
            .config
            .agent
            .openai_api_key
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || has_env(AgentProviderKind::OpenAi)
        {
            out.push(AgentProviderKind::OpenAi);
        }
        if self
            .config
            .agent
            .anthropic_api_key
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || has_env(AgentProviderKind::Anthropic)
        {
            out.push(AgentProviderKind::Anthropic);
        }
        if self
            .config
            .agent
            .openrouter_api_key
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || has_env(AgentProviderKind::OpenRouter)
        {
            out.push(AgentProviderKind::OpenRouter);
        }
        if self.config.agent.provider == AgentProviderKind::Ollama.id()
            || !self.agent_panel.discovered_models.is_empty()
        {
            out.push(AgentProviderKind::Ollama);
        }
        out
    }

    pub(crate) fn refresh_agent_discovered_models(&mut self, cx: &mut Context<Self>) {
        let cfg = self.resolve_agent_provider_config();
        let provider_id = cfg.kind.id().to_owned();
        let provider_name = cfg.kind.display_name().to_owned();
        let is_local = cfg.kind == AgentProviderKind::Ollama;
        let active_model = cfg.model.clone();
        self.provider_validating = true;
        self.agent_connection_status = Some(
            self.t(&LocalizedMessage::new(keys::PROVIDERS_VERIFYING))
                .to_string(),
        );
        if is_local {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let status = probe_local_runner(&cfg);
                let tools_ok = match &status {
                    LocalRunnerStatus::Running(models) => {
                        let m = if active_model.trim().is_empty() || !models.contains(&active_model)
                        {
                            models.first().cloned().unwrap_or_default()
                        } else {
                            active_model
                        };
                        if m.is_empty() {
                            None
                        } else {
                            check_local_model_supports_tools(&cfg, &m)
                        }
                    }
                    _ => None,
                };
                let _ = tx.send((status, tools_ok));
            });
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { rx.recv() })
                    .await;
                if let Ok((status, tools_ok)) = result {
                    let _ = this.update(cx, |shell, cx| {
                        shell.provider_validating = false;
                        shell.local_runner_status = Some(status.clone());
                        match status {
                            LocalRunnerStatus::Running(models) => {
                                let count = models.len();
                                if !models.is_empty()
                                    && (shell.config.agent.model.trim().is_empty()
                                        || !models.contains(&shell.config.agent.model))
                                {
                                    shell.config.agent.model = models[0].clone();
                                    shell.persist_config();
                                }
                                shell.agent_panel.discovered_models = models;
                                shell.provider_key_errors.remove(&provider_id);
                                if tools_ok == Some(false) {
                                    shell.local_model_no_tools =
                                        Some(shell.config.agent.model.clone());
                                } else {
                                    shell.local_model_no_tools = None;
                                }
                                let title = shell
                                    .t(
                                        &LocalizedMessage::new(keys::LOCAL_MODELS_FOUND_TITLE)
                                            .with_arg("count", count.to_string()),
                                    )
                                    .to_string();
                                let desc = shell
                                    .t(
                                        &LocalizedMessage::new(keys::PROVIDERS_VALID_DESC)
                                            .with_arg("count", count.to_string()),
                                    )
                                    .to_string();
                                shell.agent_connection_status = Some(title.clone());
                                shell.pending_provider_toasts.push_back((true, title, desc));
                            }
                            LocalRunnerStatus::NotRunning { runner } => {
                                shell.agent_panel.discovered_models.clear();
                                shell.local_model_no_tools = None;
                                let title = shell
                                    .t(
                                        &LocalizedMessage::new(keys::LOCAL_NOT_RUNNING_TITLE)
                                            .with_arg("runner", runner),
                                    )
                                    .to_string();
                                let hint_key = if cfg!(target_os = "windows") {
                                    keys::LOCAL_NOT_RUNNING_WINDOWS
                                } else if cfg!(target_os = "macos") {
                                    keys::LOCAL_NOT_RUNNING_MACOS
                                } else {
                                    keys::LOCAL_NOT_RUNNING_LINUX
                                };
                                let desc = shell.t(&LocalizedMessage::new(hint_key)).to_string();
                                shell.agent_connection_status = Some(title.clone());
                                shell
                                    .pending_provider_toasts
                                    .push_back((false, title, desc));
                            }
                            LocalRunnerStatus::NotInstalled => {
                                shell.agent_panel.discovered_models.clear();
                                shell.local_model_no_tools = None;
                                let title = shell
                                    .t(&LocalizedMessage::new(keys::LOCAL_MISSING_RUNNER_TITLE))
                                    .to_string();
                                let desc = shell
                                    .t(&LocalizedMessage::new(keys::LOCAL_MISSING_RUNNER_DESC))
                                    .to_string();
                                shell.agent_connection_status = Some(title.clone());
                                shell
                                    .pending_provider_toasts
                                    .push_back((false, title, desc));
                            }
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
            return;
        }

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(validate_provider_api_key(&cfg));
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(res) = result {
                let _ = this.update(cx, |shell, cx| {
                    shell.provider_validating = false;
                    if res.ok {
                        let count = res.models.len();
                        if !res.models.is_empty()
                            && (shell.config.agent.model.trim().is_empty()
                                || !res.models.contains(&shell.config.agent.model))
                        {
                            shell.config.agent.model = res.models[0].clone();
                            shell.persist_config();
                        }
                        shell.agent_panel.discovered_models = res.models;
                        shell.provider_key_errors.remove(&provider_id);
                        let title = shell
                            .t(
                                &LocalizedMessage::new(keys::PROVIDERS_VALID_TITLE)
                                    .with_arg("provider", provider_name.clone()),
                            )
                            .to_string();
                        let desc = shell
                            .t(
                                &LocalizedMessage::new(keys::PROVIDERS_VALID_DESC)
                                    .with_arg("count", count.to_string()),
                            )
                            .to_string();
                        shell.agent_connection_status = Some(desc.clone());
                        shell.pending_provider_toasts.push_back((true, title, desc));
                    } else {
                        let raw_detail = res.detail.unwrap_or_default();
                        let title = shell
                            .t(
                                &LocalizedMessage::new(keys::PROVIDERS_INVALID_KEY_TITLE)
                                    .with_arg("provider", provider_name.clone()),
                            )
                            .to_string();
                        let desc = if res.error_kind == Some(ProviderErrorKind::InvalidKey) {
                            shell
                                .t(
                                    &LocalizedMessage::new(keys::PROVIDERS_INVALID_KEY_DESC)
                                        .with_arg("provider", provider_name)
                                        .with_arg("reason", raw_detail),
                                )
                                .to_string()
                        } else {
                            raw_detail
                        };
                        shell.provider_key_errors.insert(provider_id, desc.clone());
                        shell.agent_connection_status = Some(format!("Error: {desc}"));
                        shell.pending_provider_toasts.push_back((false, title, desc));
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn select_local_model_with_check(
        &mut self,
        model: String,
        cx: &mut Context<Self>,
    ) {
        self.config.agent.model = model.clone();
        self.local_model_no_tools = None;
        self.persist_config();
        if self.config.agent.provider != AgentProviderKind::Ollama.id() {
            cx.notify();
            return;
        }
        let cfg = self.resolve_agent_provider_config();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(check_local_model_supports_tools(&cfg, &model));
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(Some(false)) = result {
                let _ = this.update(cx, |shell, cx| {
                    let cur = shell.config.agent.model.clone();
                    shell.local_model_no_tools = Some(cur.clone());
                    shell.pending_local_no_tools_dialog = Some(cur);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn open_local_no_tools_dialog(
        &self,
        model: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(
            &LocalizedMessage::new(keys::LOCAL_NO_TOOLS_TITLE).with_arg("model", model.clone()),
        );
        let desc = self.t(&LocalizedMessage::new(keys::LOCAL_NO_TOOLS_DESC));
        let use_lbl = self.t(
            &LocalizedMessage::new(keys::LOCAL_NO_TOOLS_USE_BTN).with_arg("model", model),
        );
        let other_lbl = self.t(&LocalizedMessage::new(keys::LOCAL_NO_TOOLS_OTHER_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            dialog
                .w(px(440.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("local-no-tools-use")
                                .ghost()
                                .label(use_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("local-no-tools-other")
                                .primary()
                                .label(other_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.home_section = crate::shell::HomeSection::Agents;
                                        s.home_agents_tab = 1;
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn request_delete_provider_key(
        &self,
        provider: AgentProviderKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pname = provider.display_name().to_owned();
        let title = self.t(
            &LocalizedMessage::new(keys::PROVIDERS_DELETE_KEY_TITLE)
                .with_arg("provider", pname.clone()),
        );
        let desc = self.t(&LocalizedMessage::new(keys::PROVIDERS_DELETE_KEY_DESC));
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::PROVIDERS_DELETE_KEY_BTN));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_CANCEL_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let pname = pname.clone();
            dialog
                .w(px(420.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("provider-del-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("provider-del-confirm")
                                .danger()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    let pn = pname.clone();
                                    sh.update(cx, |s, cx| {
                                        match provider {
                                            AgentProviderKind::Gemini => {
                                                s.config.agent.gemini_api_key = None;
                                                s.agent_gemini_key_input.update(cx, |i, cx| {
                                                    i.set_value("", win, cx);
                                                });
                                            }
                                            AgentProviderKind::OpenAi => {
                                                s.config.agent.openai_api_key = None;
                                                s.agent_openai_key_input.update(cx, |i, cx| {
                                                    i.set_value("", win, cx);
                                                });
                                            }
                                            AgentProviderKind::Anthropic => {
                                                s.config.agent.anthropic_api_key = None;
                                                s.agent_anthropic_key_input.update(cx, |i, cx| {
                                                    i.set_value("", win, cx);
                                                });
                                            }
                                            AgentProviderKind::OpenRouter => {
                                                s.config.agent.openrouter_api_key = None;
                                                s.agent_openrouter_key_input.update(cx, |i, cx| {
                                                    i.set_value("", win, cx);
                                                });
                                            }
                                            AgentProviderKind::Ollama => {}
                                        }
                                        s.provider_key_errors.remove(provider.id());
                                        s.agent_connection_status = None;
                                        s.persist_config();
                                        let done_title = s
                                            .t(
                                                &LocalizedMessage::new(
                                                    keys::PROVIDERS_DELETE_KEY_DONE_TITLE,
                                                )
                                                .with_arg("provider", pn),
                                            )
                                            .to_string();
                                        let done_desc = s
                                            .t(&LocalizedMessage::new(
                                                keys::PROVIDERS_DELETE_KEY_DONE_DESC,
                                            ))
                                            .to_string();
                                        s.pending_provider_toasts
                                            .push_back((true, done_title, done_desc));
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn refresh_acp_usage(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        if agent_id != "antigravity-acp" {
            return;
        }
        let Some(agent) = self
            .agent_panel
            .acp_registry
            .iter()
            .find(|a| a.id == agent_id)
            .cloned()
        else {
            return;
        };
        let Some(cmd) = resolve_installed_acp_command(&agent) else {
            return;
        };
        self.agent_panel.acp_quota_loading = true;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_antigravity_usage(&cmd.program));
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(snapshot) = result {
                let _ = this.update(cx, |shell, cx| {
                    shell.agent_panel.acp_quota_loading = false;
                    if let Some(snap) = snapshot {
                        shell.agent_panel.acp_quota = Some(snap);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn refresh_acp_registry(cx: &mut Context<Self>) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = fetch_acp_registry().map(|manifest| {
                cache_acp_registry_icons(&manifest.agents);
                let versions: std::collections::BTreeMap<String, String> = manifest
                    .agents
                    .iter()
                    .filter_map(|a| installed_acp_version(a).map(|v| (a.id.clone(), v)))
                    .collect();
                let installed: BTreeSet<String> = versions.keys().cloned().collect();
                (manifest.agents, installed, versions)
            });
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(res) = result {
                let _ = this.update(cx, |shell, cx| {
                    shell.acp_refreshing = false;
                    match res {
                        Ok((agents, installed, versions)) => {
                            shell.agent_panel.acp_registry = agents;
                            shell.agent_panel.installed_acp_ids = installed;
                            shell.agent_panel.installed_acp_versions = versions;
                            shell.acp_registry_status = None;
                        }
                        Err(err) => {
                            shell.acp_registry_status = Some(err.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn request_install_acp_agent(
        &self,
        agent: AcpRegistryAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.installing_acp_ids.contains(&agent.id) {
            return;
        }
        let req = inspect_acp_install_requirements(&agent);
        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_INSTALL_CONFIRM_TITLE)
                .with_arg("name", agent.name.clone()),
        );
        let desc = self.t(
            &LocalizedMessage::new(keys::AGENTS_INSTALL_CONFIRM_DESC)
                .with_arg("artifact", req.artifact),
        );
        let dep_line = match req.extra_program {
            Some(prog) => self.t(
                &LocalizedMessage::new(keys::AGENTS_INSTALL_NEEDS_EXTRA)
                    .with_arg("program", prog),
            ),
            None => self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_NO_EXTRA)),
        };
        let accept_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_ACCEPT));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            let sh = shell_ent.clone();
            let ag = agent.clone();
            dialog
                .w(px(440.))
                .title(title.clone())
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().text_sm().text_color(theme.muted_foreground).child(desc.clone()))
                        .child(
                            div()
                                .p_2p5()
                                .rounded(theme.radius)
                                .bg(theme.secondary)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(dep_line.clone()),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-install-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("acp-install-accept")
                                .primary()
                                .label(accept_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.install_acp_registry_agent(ag.clone(), cx);
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn request_uninstall_acp_agent(
        &self,
        agent_id: String,
        agent_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_UNINSTALL_CONFIRM_TITLE)
                .with_arg("name", agent_name.clone()),
        );
        let size_bytes = acp_agent_installed_size_bytes(&agent_id);
        let desc = if size_bytes > 0 {
            let size_str = crate::agent::views::settings_providers::acp_card::format_acp_bytes(size_bytes);
            self.t(
                &LocalizedMessage::new(keys::AGENTS_UNINSTALL_CONFIRM_DESC_SIZE)
                    .with_arg("name", agent_name.clone())
                    .with_arg("size", size_str),
            )
        } else {
            self.t(
                &LocalizedMessage::new(keys::AGENTS_UNINSTALL_CONFIRM_DESC)
                    .with_arg("name", agent_name.clone()),
            )
        };
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_UNINSTALL_BTN));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_CONFLICT_CANCEL));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let id = agent_id.clone();
            let name = agent_name.clone();
            dialog
                .w(px(420.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-uninstall-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("acp-uninstall-confirm")
                                .danger()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        s.remove_acp_registry_agent(&id, Some(&name), cx);
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn is_acp_agent_connected(&self, agent_id: &str) -> bool {
        self.agent_panel.threads.iter().any(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == agent_id)
                && t.acp_session_id.is_some()
                && self.acp_sessions.contains_key(&t.id)
        })
    }

    pub(crate) fn request_logout_acp_agent(
        &self,
        agent_id: String,
        agent_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_TITLE)
                .with_arg("name", agent_name.clone()),
        );
        let desc = self.t(
            &LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_DESC)
                .with_arg("name", agent_name),
        );
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_LOGOUT_CONFIRM_BTN));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_CANCEL_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let id = agent_id.clone();
            dialog
                .w(px(400.))
                .title(title.clone())
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(desc.clone()))
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-home-logout-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child(
                            Button::new("acp-home-logout-confirm")
                                .danger()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| {
                                        let matching_tids: Vec<String> = s
                                            .agent_panel
                                            .threads
                                            .iter()
                                            .filter(|t| matches!(
                                                &t.kind,
                                                folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id: tid, .. } if tid == &id
                                            ))
                                            .map(|t| t.id.clone())
                                            .collect();
                                        for tid in matching_tids {
                                            if let Some(session) = s.acp_sessions.get(&tid) {
                                                session.logout();
                                            }
                                            if let Some(thread) = s
                                                .agent_panel
                                                .threads
                                                .iter_mut()
                                                .find(|t| t.id == tid)
                                            {
                                                thread.acp_session_id = None;
                                                thread.acp_models.clear();
                                                thread.acp_current_model = None;
                                                thread.acp_config_options.clear();
                                                thread.acp_tier = None;
                                            }
                                        }
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    pub(crate) fn connect_acp_agent_from_home(
        &mut self,
        agent: AcpRegistryAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has_known_methods = self.agent_panel.threads.iter().any(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == &agent.id)
                && t.acp_auth_prompt.is_some()
        });
        if has_known_methods {
            self.open_acp_login_dialog(agent, window, cx);
            return;
        }

        let ws_root = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().to_path_buf())
            .unwrap_or_default();
        let existing_tid = self.agent_panel.threads.iter().find_map(|t| {
            matches!(&t.kind, folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. } if id == &agent.id)
                .then(|| t.id.clone())
        });
        let tid = if let Some(tid) = existing_tid {
            tid
        } else {
            let thread = crate::agent::panel::AgentThread::with_kind(
                ws_root.clone(),
                agent.name.clone(),
                folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                    id: agent.id.clone(),
                    name: agent.name.clone(),
                },
            );
            let tid = thread.id.clone();
            self.agent_panel.threads.push(thread);
            self.agent_panel.active_thread = self.agent_panel.threads.len().saturating_sub(1);
            tid
        };
        if let Some(t) = self.agent_panel.threads.iter_mut().find(|t| t.id == tid) {
            t.acp_auth_awaiting_session = true;
        }
        self.pending_acp_connect_dialog_id = Some(agent.id.clone());
        self.ensure_acp_session_for_thread(&tid, &agent.id, &agent.name, ws_root, cx);
        cx.notify();
    }

    pub(crate) fn open_acp_login_dialog(
        &mut self,
        agent: AcpRegistryAgent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known_methods = self
            .agent_panel
            .threads
            .iter()
            .find_map(|t| match &t.kind {
                folio_agent::infrastructure::threads::ThreadKind::AcpAgent { id, .. }
                    if id == &agent.id =>
                {
                    t.acp_auth_prompt.as_ref().map(|(_, m)| m.clone())
                }
                _ => None,
            })
            .unwrap_or_default();

        let mut options: Vec<(String, String, String)> = known_methods
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    m.name.clone(),
                    m.description.clone().unwrap_or_default(),
                )
            })
            .collect();
        let term_title = self
            .t(&LocalizedMessage::new(keys::AGENTS_AUTH_TERMINAL_BTN))
            .to_string();
        let term_desc = self
            .t(
                &LocalizedMessage::new(keys::AGENTS_AUTH_TERMINAL_DESC)
                    .with_arg("name", agent.name.clone()),
            )
            .to_string();
        options.push(("__terminal__".to_owned(), term_title, term_desc));

        let initial_id = options
            .first()
            .map(|(id, _, _)| id.clone())
            .unwrap_or_else(|| "__terminal__".to_owned());
        let selected_ent: Entity<String> = cx.new(|_| initial_id);

        let title = self.t(
            &LocalizedMessage::new(keys::AGENTS_AUTH_TITLE).with_arg("name", agent.name.clone()),
        );
        let desc = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_DESC));
        let not_now_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_NOT_NOW_BTN));
        let continue_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_AUTH_CONTINUE_BTN));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, cx| {
            let sh = shell_ent.clone();
            let ag = agent.clone();
            let sel = selected_ent.clone();
            let current_sel = selected_ent.read(cx).clone();
            let theme = cx.theme();

            let mut list = v_flex().gap_2();
            for (ix, (opt_id, opt_title, opt_desc)) in options.iter().enumerate() {
                let is_selected = current_sel == *opt_id;
                let opt_id_click = opt_id.clone();
                let sel_click = sel.clone();
                list = list.child(
                    div()
                        .id(("acp-login-opt", ix))
                        .w_full()
                        .cursor_pointer()
                        .p_3()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(if is_selected {
                            theme.primary
                        } else {
                            theme.border
                        })
                        .bg(if is_selected {
                            theme.primary.opacity(0.08)
                        } else {
                            theme.background
                        })
                        .h_flex()
                        .items_start()
                        .gap_3()
                        .on_click(move |_, _, cx| {
                            sel_click.update(cx, |s, cx| {
                                *s = opt_id_click.clone();
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .mt(px(2.0))
                                .size(px(16.0))
                                .rounded_full()
                                .border_1()
                                .border_color(if is_selected {
                                    theme.primary
                                } else {
                                    theme.muted_foreground
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(is_selected.then(|| {
                                    div().size(px(8.0)).rounded_full().bg(theme.primary)
                                })),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child(opt_title.clone()),
                                )
                                .children((!opt_desc.trim().is_empty()).then(|| {
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(opt_desc.clone())
                                })),
                        ),
                );
            }

            dialog
                .w(px(460.))
                .title(title.clone())
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(desc.clone()),
                        )
                        .child(list),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("acp-login-later")
                                .ghost()
                                .label(not_now_lbl.clone())
                                .on_click(|_, win, cx| win.close_dialog(cx)),
                        )
                        .child({
                            let methods_outer = known_methods.clone();
                            Button::new("acp-login-continue")
                                .primary()
                                .label(continue_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    let chosen = sel.read(cx).clone();
                                    let ag_run = ag.clone();
                                    let methods_snap = methods_outer.clone();
                                    sh.update(cx, |s, cx| {
                                        let kind = folio_agent::infrastructure::threads::ThreadKind::AcpAgent {
                                            id: ag_run.id.clone(),
                                            name: ag_run.name.clone(),
                                        };
                                        s.start_new_agent_thread_kind(&kind, win, cx);
                                        if chosen == "__terminal__" {
                                            if let Some(m) = methods_snap
                                                .iter()
                                                .find_map(|m| m.terminal_auth_command())
                                                && let Some(cmd) = m.command.or_else(|| {
                                                    folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command(&ag_run)
                                                        .map(|r| r.program.to_string_lossy().into_owned())
                                                })
                                            {
                                                let full_cmd = folio_agent::infrastructure::threads::build_cli_launch_command(
                                                    &cmd,
                                                    &m.args,
                                                    None,
                                                    None,
                                                );
                                                s.agent_panel.current_thread_mut().acp_auth_awaiting_session = true;
                                                s.launch_terminal_auth_command(&ag_run.name, full_cmd, win, cx);
                                            } else if let Some(resolved) = folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command(&ag_run) {
                                                let prog = resolved.program.to_string_lossy().into_owned();
                                                let full_cmd = folio_agent::infrastructure::threads::build_cli_launch_command(
                                                    &prog,
                                                    &["login".to_owned()],
                                                    None,
                                                    None,
                                                );
                                                s.agent_panel.current_thread_mut().acp_auth_awaiting_session = true;
                                                s.launch_terminal_auth_command(&ag_run.name, full_cmd, win, cx);
                                            }
                                        } else {
                                            let tid = s.agent_panel.current_thread().map(|t| t.id.clone()).unwrap_or_default();
                                            if let Some(session) = s.acp_sessions.get(&tid) {
                                                let t_mut = s.agent_panel.current_thread_mut();
                                                t_mut.acp_connecting = true;
                                                t_mut.acp_auth_awaiting_session = true;
                                                session.authenticate(chosen.clone());
                                            }
                                            s.home_section = crate::shell::HomeSection::Compose;
                                        }
                                        cx.notify();
                                    });
                                    win.close_dialog(cx);
                                })
                        })
                )
        });
    }

    pub(crate) fn cancel_acp_install(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        if let Some(flag) = self.acp_install_cancels.get(agent_id) {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
        cx.notify();
    }

    pub(crate) fn install_acp_registry_agent(&mut self, agent: AcpRegistryAgent, cx: &mut Context<Self>) {
        let agent_id = agent.id.clone();
        if self.installing_acp_ids.contains(&agent_id) {
            return;
        }
        match agent.check_compatibility() {
            AcpCompatibility::Supported => {}
            AcpCompatibility::UnsupportedPlatform { reason } => {
                self.acp_registry_status = Some(format!("{}: {reason}", agent.name));
                self.pending_acp_install_toasts
                    .push_back((false, agent.clone(), Some(reason.clone())));
                self.acp_recent_reactions
                    .insert(agent_id, (false, Some(reason), std::time::Instant::now()));
                self.ensure_lsp_animation_ticker(cx);
                cx.notify();
                return;
            }
            AcpCompatibility::MissingTool { tool } => {
                let reason = format!("Requires `{tool}` on PATH");
                self.acp_registry_status = Some(format!("{}: {reason}", agent.name));
                self.pending_acp_install_toasts
                    .push_back((false, agent.clone(), Some(reason.clone())));
                self.acp_recent_reactions
                    .insert(agent_id, (false, Some(reason), std::time::Instant::now()));
                self.ensure_lsp_animation_ticker(cx);
                cx.notify();
                return;
            }
        }
        self.installing_acp_ids.insert(agent_id.clone());
        self.acp_install_progress.remove(&agent_id);
        let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.acp_install_cancels
            .insert(agent_id.clone(), std::sync::Arc::clone(&cancel_flag));
        self.pending_acp_progress_toasts.push_back(agent.clone());
        let in_prog = self.t(
            &LocalizedMessage::new(keys::AGENTS_INSTALL_IN_PROGRESS)
                .with_arg("name", agent.name.clone()),
        );
        self.acp_registry_status = Some(in_prog.to_string());
        self.ensure_lsp_animation_ticker(cx);

        let progress_slot: std::sync::Arc<std::sync::Mutex<Option<AcpInstallProgress>>> =
            std::sync::Arc::new(std::sync::Mutex::new(None));
        let progress_bg = std::sync::Arc::clone(&progress_slot);
        let done_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done_bg = std::sync::Arc::clone(&done_flag);

        let id_poll = agent_id.clone();
        let slot_poll = std::sync::Arc::clone(&progress_slot);
        let done_poll = std::sync::Arc::clone(&done_flag);
        cx.spawn(async move |this, cx| {
            let mut last: Option<AcpInstallProgress> = None;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(80))
                    .await;
                let cur = slot_poll.lock().ok().and_then(|g| *g);
                if cur != last
                    && let Some(prog) = cur
                {
                    last = Some(prog);
                    let _ = this.update(cx, |shell, cx| {
                        shell.acp_install_progress.insert(id_poll.clone(), prog);
                        cx.notify();
                    });
                }
                if done_poll.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
            }
        })
        .detach();

        let agent_for_task = agent.clone();
        let agent_ver = agent.version.clone();
        let cancel_bg = std::sync::Arc::clone(&cancel_flag);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = install_acp_agent_with_progress_and_cancel(
                &agent_for_task,
                Some(&cancel_bg),
                |prog| {
                    if let Ok(mut g) = progress_bg.lock() {
                        *g = Some(prog);
                    }
                },
            );
            done_bg.store(true, std::sync::atomic::Ordering::Release);
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(res) = result {
                let _ = this.update(cx, |shell, cx| {
                    shell.installing_acp_ids.remove(&agent_id);
                    shell.acp_install_progress.remove(&agent_id);
                    shell.acp_install_cancels.remove(&agent_id);
                    shell
                        .pending_acp_progress_toasts
                        .retain(|a| a.id != agent_id);
                    match res {
                        Ok(_) => {
                            shell.agent_panel.installed_acp_ids.insert(agent_id.clone());
                            if !agent_ver.is_empty() {
                                shell
                                    .agent_panel
                                    .installed_acp_versions
                                    .insert(agent_id.clone(), agent_ver.clone());
                            }
                            shell.acp_registry_status = None;
                            shell
                                .pending_acp_install_toasts
                                .push_back((true, agent.clone(), None));
                            shell
                                .acp_recent_reactions
                                .insert(agent_id, (true, None, std::time::Instant::now()));
                        }
                        Err(err) => {
                            let cancelled =
                                cancel_flag.load(std::sync::atomic::Ordering::Acquire);
                            let msg = if cancelled {
                                shell
                                    .t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCELLED))
                                    .to_string()
                            } else {
                                err.to_string()
                            };
                            shell.acp_registry_status = Some(msg.clone());
                            shell
                                .pending_acp_install_toasts
                                .push_back((false, agent.clone(), Some(msg.clone())));
                            shell
                                .acp_recent_reactions
                                .insert(agent_id, (false, Some(msg), std::time::Instant::now()));
                        }
                    }
                    shell.ensure_lsp_animation_ticker(cx);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn remove_acp_registry_agent(
        &mut self,
        id: &str,
        display_name: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let freed_bytes = acp_agent_installed_size_bytes(id);
        let _ = remove_acp_agent(id);
        self.agent_panel.installed_acp_ids.remove(id);
        self.agent_panel.installed_acp_versions.remove(id);
        self.acp_registry_status = None;
        let label = display_name.unwrap_or(id).to_owned();
        self.pending_acp_uninstall_toasts
            .push_back((label, freed_bytes));
        self.acp_recent_reactions.insert(
            id.to_owned(),
            (true, Some("Removed".to_owned()), std::time::Instant::now()),
        );
        self.ensure_lsp_animation_ticker(cx);
        cx.notify();
    }

    pub(crate) fn pick_acp_additional_directory(cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                let _ = this.update(cx, |shell, cx| {
                    let s = dir.to_string_lossy().into_owned();
                    if !shell.config.agent.additional_directories.contains(&s) {
                        shell.config.agent.additional_directories.push(s);
                        shell.persist_config();
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(crate) fn resolve_agent_provider_config(&self) -> ProviderRequestConfig {
        let kind = AgentProviderKind::from_id(&self.config.agent.provider);
        let explicit_key = match kind {
            AgentProviderKind::Gemini => self
                .config
                .agent
                .gemini_api_key
                .clone()
                .or_else(|| self.config.agent.api_key.clone()),
            AgentProviderKind::OpenAi => self
                .config
                .agent
                .openai_api_key
                .clone()
                .or_else(|| self.config.agent.api_key.clone()),
            AgentProviderKind::Anthropic => self
                .config
                .agent
                .anthropic_api_key
                .clone()
                .or_else(|| self.config.agent.api_key.clone()),
            AgentProviderKind::OpenRouter => self
                .config
                .agent
                .openrouter_api_key
                .clone()
                .or_else(|| self.config.agent.api_key.clone()),
            AgentProviderKind::Ollama => None,
        };
        ProviderRequestConfig {
            kind,
            model: self.config.agent.model.clone(),
            api_key: explicit_key,
            base_url: self.config.agent.base_url.clone(),
        }
    }

}
