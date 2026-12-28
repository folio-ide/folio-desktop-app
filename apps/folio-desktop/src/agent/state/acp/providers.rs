//! Presentation/application state for the Agent bounded context.

use crate::shell::FolioShell;
use folio_agent::infrastructure::provider::{
    AgentProviderKind, LocalRunnerStatus, ProviderErrorKind, ProviderRequestConfig,
    check_local_model_supports_tools, probe_local_runner, validate_provider_api_key,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex};
use gpui_kit::gpui::{
    Context, ParentElement as _,
    Styled as _, Window, div, px,
};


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
