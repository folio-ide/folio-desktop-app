//! Presentation/application state for the Agent bounded context.

use crate::shell::FolioShell;
use folio_agent::infrastructure::provider::{
    AgentProviderKind, ProviderRequestConfig, discover_provider_models,
};
use folio_extensions::infrastructure::acp_registry::{
    AcpCompatibility, AcpInstallProgress, AcpRegistryAgent, acp_agent_installed_size_bytes,
    cache_acp_registry_icons, fetch_acp_registry, fetch_antigravity_usage,
    inspect_acp_install_requirements, install_acp_agent_with_progress_and_cancel,
    installed_acp_version, remove_acp_agent, resolve_installed_acp_command,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{Context, FontWeight, ParentElement as _, Styled as _, Window, div, px};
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
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(discover_provider_models(&cfg));
        });
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { rx.recv() })
                .await;
            if let Ok(res) = result {
                let _ = this.update(cx, |shell, cx| {
                    match res {
                        Ok(models) => {
                            let count = models.len();
                            shell.agent_panel.discovered_models = models;
                            shell.agent_connection_status =
                                Some(format!("Connected ({count} models)"));
                        }
                        Err(err) => {
                            shell.agent_connection_status = Some(format!("Error: {err}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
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
