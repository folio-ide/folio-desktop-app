//! Presentation views for the Agent bounded context.

pub(crate) mod acp_card;

use crate::agent::AgentSettingsTab;
use crate::shell::settings::views::render_action_row;
use crate::shell::FolioShell;
use folio_agent::infrastructure::provider::AgentProviderKind;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    Anchor, Context, FontWeight, IntoElement,
    ParentElement as _, Styled as _, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

impl FolioShell {
    pub(crate) fn render_agent_settings_tabbed(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_idx = match self.agent_settings_tab {
            AgentSettingsTab::General => 0,
            AgentSettingsTab::Providers => 1,
            AgentSettingsTab::AcpRegistry => 2,
        };
        let tab_bar = TabBar::new("agent-settings-tabs")
            .pill()
            .selected_index(selected_idx)
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                this.agent_settings_tab = match *idx {
                    0 => AgentSettingsTab::General,
                    1 => AgentSettingsTab::Providers,
                    _ => AgentSettingsTab::AcpRegistry,
                };
                cx.notify();
            }))
            .child(Tab::new().label("General"))
            .child(Tab::new().label("LLM Providers"))
            .child(Tab::new().label(format!(
                "ACP Registry ({})",
                self.agent_panel.acp_registry.len()
            )));

        let content = match self.agent_settings_tab {
            AgentSettingsTab::General => self.render_acp_options_card(cx).into_any_element(),
            AgentSettingsTab::Providers => {
                self.render_llm_providers_settings(cx).into_any_element()
            }
            AgentSettingsTab::AcpRegistry => {
                self.render_acp_registry_settings(cx).into_any_element()
            }
        };

        div()
            .w_full()
            .v_flex()
            .gap_4()
            .child(tab_bar)
            .child(content)
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_llm_providers_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_provider = AgentProviderKind::from_id(&self.config.agent.provider);
        let active_model = if self.config.agent.model.trim().is_empty() {
            active_provider.default_model().to_owned()
        } else {
            self.config.agent.model.clone()
        };

        let active_provider_idx = AgentProviderKind::ALL
            .iter()
            .position(|p| *p == active_provider)
            .unwrap_or(0);
        let mut provider_pills = TabBar::new("agent-provider-tabs")
            .pill()
            .selected_index(active_provider_idx)
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                if let Some(prov) = AgentProviderKind::ALL.get(*idx) {
                    prov.id().clone_into(&mut this.config.agent.provider);
                    prov.default_model()
                        .clone_into(&mut this.config.agent.model);
                    this.agent_panel.discovered_models.clear();
                    this.agent_connection_status = None;
                    this.persist_config();
                    let has_key = *prov == AgentProviderKind::Ollama
                        || !this.resolve_agent_provider_config().api_key.as_deref().unwrap_or("").trim().is_empty()
                        || prov
                            .env_var_name()
                            .and_then(|v| std::env::var(v).ok())
                            .is_some_and(|s| !s.trim().is_empty());
                    if has_key {
                        this.refresh_agent_discovered_models(cx);
                    }
                    cx.notify();
                }
            }));
        for provider in AgentProviderKind::ALL {
            provider_pills = provider_pills.child(Tab::new().label(provider.display_name()));
        }

        let key_configured = match active_provider {
            AgentProviderKind::Gemini => self
                .config
                .agent
                .gemini_api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            AgentProviderKind::OpenAi => self
                .config
                .agent
                .openai_api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            AgentProviderKind::Anthropic => self
                .config
                .agent
                .anthropic_api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            AgentProviderKind::OpenRouter => self
                .config
                .agent
                .openrouter_api_key
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            AgentProviderKind::Ollama => true,
        };
        let env_configured = active_provider
            .env_var_name()
            .and_then(|v| std::env::var(v).ok())
            .is_some_and(|s| !s.trim().is_empty());

        let (status_badge, status_color) = if active_provider == AgentProviderKind::Ollama {
            (
                self.t(&LocalizedMessage::new(keys::PROVIDERS_STATUS_LOCAL)),
                cx.theme().success,
            )
        } else if key_configured {
            (
                self.t(&LocalizedMessage::new(keys::PROVIDERS_STATUS_SAVED)),
                cx.theme().success,
            )
        } else if env_configured {
            (
                self.t(&LocalizedMessage::new(keys::PROVIDERS_STATUS_ENV)),
                cx.theme().primary,
            )
        } else {
            (
                self.t(&LocalizedMessage::new(keys::PROVIDERS_STATUS_MISSING)),
                cx.theme().warning,
            )
        };

        let key_error = self.provider_key_errors.get(active_provider.id()).cloned();
        let key_input_entity = match active_provider {
            AgentProviderKind::Gemini => Some(&self.agent_gemini_key_input),
            AgentProviderKind::OpenAi => Some(&self.agent_openai_key_input),
            AgentProviderKind::Anthropic => Some(&self.agent_anthropic_key_input),
            AgentProviderKind::OpenRouter => Some(&self.agent_openrouter_key_input),
            AgentProviderKind::Ollama => None,
        };
        let key_label = self.t(
            &LocalizedMessage::new(keys::PROVIDERS_API_KEY_LABEL)
                .with_arg("provider", active_provider.display_name().to_owned()),
        );
        let delete_key_lbl = self.t(&LocalizedMessage::new(keys::PROVIDERS_DELETE_KEY_BTN));
        let key_row = key_input_entity.map(|input_ent| {
            let input_box = div()
                .w(px(280.0))
                .when(key_error.is_some(), |d| {
                    d.rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().danger)
                })
                .child(Input::new(input_ent).small().mask_toggle());

            let right_controls = div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(input_box)
                .when(key_configured, |d| {
                    d.child(
                        Button::new("provider-delete-key")
                            .danger()
                            .outline()
                            .small()
                            .label(delete_key_lbl.clone())
                            .on_click(cx.listener(move |this, _, win, cx| {
                                this.request_delete_provider_key(active_provider, win, cx);
                            })),
                    )
                });

            div()
                .w_full()
                .v_flex()
                .gap_1p5()
                .child(render_action_row(key_label, right_controls, cx))
                .when_some(key_error.clone(), |d, err| {
                    d.child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(Icon::new(LucideIcon::CircleX).xsmall())
                            .child(err),
                    )
                })
        });

        let external_agent_name = self
            .agent_panel
            .external_agents
            .first()
            .map(|c| c.name.clone())
            .or_else(|| {
                self.agent_panel.installed_acp_ids.iter().next().map(|id| {
                    self.agent_panel
                        .acp_registry
                        .iter()
                        .find(|a| &a.id == id)
                        .map_or_else(|| id.clone(), |a| a.name.clone())
                })
            });
        let opencode_banner = external_agent_name.map(|agent_name| {
            let oc_title = self.t(
                &LocalizedMessage::new(keys::PROVIDERS_OPENCODE_ISOLATED_TITLE)
                    .with_arg("agent", agent_name),
            );
            let oc_desc = self.t(&LocalizedMessage::new(keys::PROVIDERS_OPENCODE_ISOLATED_DESC));
            div()
                .w_full()
                .p_3()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .h_flex()
                .items_start()
                .gap_2p5()
                .child(
                    Icon::new(LucideIcon::Info)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(oc_title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(oc_desc),
                        ),
                )
        });

        let card = div()
            .w_full()
            .v_flex()
            .gap_3()
            .p_4()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(active_provider.display_name()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(cx.theme().radius)
                                    .bg(cx.theme().background)
                                    .text_color(status_color)
                                    .child(status_badge),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .children(self.agent_connection_status.as_ref().map(|status| {
                                div()
                                    .text_xs()
                                    .text_color(if status.starts_with("Error") {
                                        cx.theme().danger
                                    } else {
                                        cx.theme().success
                                    })
                                    .child(status.clone())
                            }))
                            .child(
                                Button::new("settings-agent-test-conn")
                                    .outline()
                                    .small()
                                    .loading(self.provider_validating)
                                    .label(if self.provider_validating {
                                        self.t(&LocalizedMessage::new(keys::PROVIDERS_VERIFYING))
                                    } else {
                                        self.t(&LocalizedMessage::new(keys::PROVIDERS_VERIFY_BTN))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_agent_discovered_models(cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(render_action_row(
                self.t(&LocalizedMessage::new(keys::PROVIDERS_DEFAULT_MODEL)),
                {
                    let models_list: Vec<String> = if !self.agent_panel.discovered_models.is_empty()
                    {
                        self.agent_panel.discovered_models.clone()
                    } else {
                        active_provider
                            .preset_models()
                            .iter()
                            .map(|s| (*s).to_owned())
                            .collect()
                    };
                    let shell_ent = cx.entity();
                    Button::new("settings-agent-model")
                        .outline()
                        .small()
                        .icon(LucideIcon::ChevronDown)
                        .label(active_model)
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                            for m in &models_list {
                                let m_sel = m.clone();
                                let sh = shell_ent.clone();
                                menu = menu.item(PopupMenuItem::new(m.clone()).on_click(
                                    move |_, _, cx| {
                                        sh.update(cx, |this, cx| {
                                            this.config.agent.model = m_sel.clone();
                                            this.persist_config();
                                            cx.notify();
                                        });
                                    },
                                ));
                            }
                            menu
                        })
                },
                cx,
            ))
            .children(key_row)
            .children((active_provider == AgentProviderKind::Ollama).then(|| {
                let url_label = self.t(&LocalizedMessage::new(keys::PROVIDERS_LOCAL_URL_LABEL));
                div()
                    .w_full()
                    .v_flex()
                    .gap_2()
                    .child(render_action_row(
                        url_label,
                        div()
                            .w(px(280.0))
                            .child(Input::new(&self.agent_local_base_url_input).small()),
                        cx,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::PROVIDERS_OLLAMA_HINT))),
                    )
            }));

        div()
            .w_full()
            .v_flex()
            .gap_3()
            .child(provider_pills)
            .child(card)
            .when_some(opencode_banner, |d, banner| d.child(banner))
    }

}
