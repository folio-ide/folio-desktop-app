mod selectors;

use std::rc::Rc;

use super::super::super::*;
use crate::agent::panel::{
    AgentPanelLabels, render_agent_feed_scroller, render_composer_and_meter,
};
use folio_agent::infrastructure::provider::AgentProviderKind;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;

impl FolioShell {
    pub(super) fn render_home_compose(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hero_title = self.t(&LocalizedMessage::new(keys::HOME_HERO_TITLE));
        let hero_subtitle = self.t(&LocalizedMessage::new(keys::HOME_HERO_SUBTITLE));
        let typst_note = self.t(&LocalizedMessage::new(keys::HOME_TYPST_INCLUDED));

        let metrics = crate::layout_metrics::LayoutMetrics::from_window(window);
        let logo_el = super::logo_animation::render_home_pixel_logo(
            "home-hero-folio-logo",
            metrics.home_logo_width(),
            cx.theme().primary,
            window,
            cx,
        );

        let hero = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .v_flex()
            .items_center()
            .justify_center()
            .gap_4()
            .child(logo_el)
            .child(
                div()
                    .v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(hero_title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .text_center()
                            .child(hero_subtitle),
                    ),
            );

        let bottom_composer = div()
            .w_full()
            .max_w(px(metrics.home_composer_max_width()))
            .v_flex()
            .items_center()
            .gap_2()
            .child(self.render_home_agent_and_composer(window, cx))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        Icon::new(IconName::Check)
                            .xsmall()
                            .text_color(cx.theme().success),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(typst_note),
                    ),
            );

        let active_thread = self.agent_panel.current_thread();
        let has_chat_activity = self.agent_panel.running
            || active_thread.is_some_and(|t| {
                !t.entries.is_empty()
                    || t.acp_connecting
                    || t.acp_auth_prompt.is_some()
                    || t.acp_trust_prompt.is_some()
            });

        let upper_area = if has_chat_activity {
            self.render_home_chat_feed(metrics.home_composer_max_width(), cx)
                .into_any_element()
        } else {
            hero.into_any_element()
        };

        let root = div()
            .size_full()
            .v_flex()
            .items_center()
            .justify_between()
            .child(upper_area)
            .child(bottom_composer);
        self.apply_agent_typography(root)
    }

    fn render_home_chat_feed(
        &self,
        max_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_provider = AgentProviderKind::from_id(&self.config.agent.provider);
        let active_model = if self.config.agent.model.trim().is_empty() {
            active_provider.default_model().to_owned()
        } else {
            self.config.agent.model.clone()
        };
        let callbacks = Self::build_agent_panel_callbacks(cx);
        let auth_texts = self.acp_auth_texts();
        let balance_texts = self.provider_balance_texts();
        let feed = render_agent_feed_scroller(
            &self.agent_panel,
            &self.agent_scroller,
            &active_model,
            cx.theme().background,
            auth_texts.as_ref(),
            balance_texts.as_ref(),
            &Rc::new(callbacks.authenticate_acp),
            &Rc::new(callbacks.login_acp_terminal),
            &Rc::new(callbacks.cancel_acp_connect),
            &Rc::new(callbacks.trust_acp_workspace_terminal),
            &Rc::new(callbacks.send_or_stop),
            &Rc::new(callbacks.toggle_model_picker),
            &Rc::new(callbacks.toggle_skill),
            &Rc::new(callbacks.toggle_work_group),
            &Rc::new(callbacks.open_tool_diff),
            &Rc::new(callbacks.toggle_entry_expand),
            &Rc::new(callbacks.copy_text),
            &Rc::new(callbacks.respond_permission),
            cx,
        );
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(max_w))
            .child(feed)
    }

    fn render_home_agent_and_composer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_thread = self.agent_panel.current_thread();
        let active_kind = active_thread.map_or(ThreadKind::FolioAgent, |t| t.kind.clone());
        let active_provider = AgentProviderKind::from_id(&self.config.agent.provider);
        let active_model = if self.config.agent.model.trim().is_empty() {
            active_provider.default_model().to_owned()
        } else {
            self.config.agent.model.clone()
        };
        let configured_providers = self.configured_agent_providers();
        let labels = AgentPanelLabels {
            title: self.t(&LocalizedMessage::new(keys::AGENT_PANEL_TITLE)),
            send: self.t(&LocalizedMessage::new(keys::AGENT_SEND)),
            restore_checkpoint: self.t(&LocalizedMessage::new(keys::AGENT_RESTORE_CHECKPOINT)),
            model_badge: active_model.clone().into(),
            auth_texts: None,
            logout_menu_label: None,
            no_session_badge: None,
            balance_texts: None,
            local_processed_badge: None,
        };

        let callbacks = Self::build_agent_panel_callbacks(cx);
        let (context_meter, prompt_box) = render_composer_and_meter(
            &self.agent_panel,
            &labels,
            &self.agent_prompt_input,
            &[],
            active_provider,
            &active_model,
            &configured_providers,
            active_thread,
            true,
            &Rc::new(callbacks.toggle_skill),
            &Rc::new(callbacks.attach_file),
            &Rc::new(callbacks.remove_attached_file),
            &Rc::new(callbacks.select_provider_model),
            &Rc::new(callbacks.toggle_diagnostics_ctx),
            &Rc::new(callbacks.toggle_selection_ctx),
            &Rc::new(callbacks.toggle_git_ctx),
            &Rc::new(callbacks.run_slash_command),
            &Rc::new(callbacks.select_acp_model),
            &Rc::new(callbacks.select_acp_mode),
            &Rc::new(callbacks.open_external_url),
            &Rc::new(callbacks.open_settings),
            &Rc::new(callbacks.set_acp_config_option),
            &Rc::new(callbacks.hover_acp_model),
            &Rc::new(callbacks.hover_usage),
            &Rc::new(callbacks.preview_attached_image),
            &Rc::new(callbacks.toggle_voice_playback),
            &Rc::new(callbacks.toggle_voice_recording),
            callbacks.compact_thread,
            callbacks.toggle_mode_picker,
            callbacks.toggle_model_picker,
            callbacks.cycle_voice_device,
            callbacks.discard_voice_recording,
            callbacks.toggle_attach_menu,
            callbacks.toggle_mode,
            callbacks.toggle_skills_popover,
            callbacks.composer_key_down,
            callbacks.send_or_stop,
            cx,
        );

        let adapt_btn = self.home_selected_project.as_ref().and_then(|proj| {
            let needs_adapt = !folio_agent::application::migration::inspect_workspace_structure(
                proj,
            )
            .is_folio_compliant;
            let already_delegating =
                self.agent_panel.active_skill.as_deref() == Some("folio-project-migration");
            (needs_adapt && !already_delegating).then(|| {
                let path = proj.clone();
                Button::new("home-compose-adapt-btn")
                    .outline()
                    .xsmall()
                    .icon(LucideIcon::FolderSync)
                    .label(self.t(&LocalizedMessage::new(keys::HOME_COMPOSE_ADAPT_TO_FOLIO)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let scan =
                            folio_agent::application::migration::scan_folder_for_conversion(&path);
                        this.convert_folder_path = Some(path.clone());
                        this.convert_folder_scan = Some(scan);
                        this.open_convert_folder_view(cx);
                    }))
            })
        });

        let top_bar = div()
            .w_full()
            .px_3()
            .h_flex()
            .items_center()
            .gap_1p5()
            .child(self.render_home_agent_selector(&active_kind, window, cx))
            .child(self.render_home_project_selector(window, cx))
            .child(self.render_home_branch_selector(window, cx))
            .children(adapt_btn);

        div()
            .w_full()
            .relative()
            .v_flex()
            .gap_1()
            .child(top_bar)
            .children(context_meter)
            .child(prompt_box)
    }

}

pub(super) use selectors::render_agent_kind_icon;
