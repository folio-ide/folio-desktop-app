mod render;

use folio_agent::application::proposal::parse_document_proposal;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_authoring::workspace::{
    DocumentLanguage, ProjectArchitecture, StylePreset,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::{Context, PathPromptOptions, Window};

use crate::agent::panel::AgentChatEntry;
use crate::shell::{FolioShell, HomeSection};

use super::{slugify_prompt_project, unique_project_dir_name};

impl FolioShell {
    pub(crate) fn open_document_proposal(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let style_pairs: Vec<(String, String)> = self
            .available_style_packs
            .iter()
            .map(|p| (p.id.clone(), p.label.clone()))
            .collect();
        let parsed = parse_document_proposal(&prompt, &style_pairs);

        self.proposal_prompt_text = prompt.clone();
        self.proposal_layout = self.new_project_layout;
        self.proposal_error = None;

        if let Some(matched_id) = parsed.matched_style_id {
            self.proposal_preset_id = matched_id;
            self.proposal_style_detected = true;
            self.proposal_missing_style = None;
        } else {
            self.proposal_preset_id = if self
                .available_style_packs
                .iter()
                .any(|p| p.id == self.new_project_preset_id)
            {
                self.new_project_preset_id.clone()
            } else {
                self.available_style_packs
                    .first()
                    .map_or_else(|| "default".to_owned(), |p| p.id.clone())
            };
            self.proposal_style_detected = false;
            self.proposal_missing_style = parsed.missing_requested_style;
        }

        if let Some(lang_code) = parsed.detected_language {
            self.proposal_language = if lang_code == "en" {
                DocumentLanguage::En
            } else {
                DocumentLanguage::Es
            };
            self.proposal_language_detected = true;
        } else {
            self.proposal_language = self.default_document_language();
            self.proposal_language_detected = false;
        }

        self.proposal_parent_dir = self.new_project_parent_dir.clone();
        let suggested_name =
            unique_project_dir_name(&self.proposal_parent_dir, &slugify_prompt_project(&prompt));
        self.proposal_name_input.update(cx, |state, cx| {
            state.set_value(suggested_name, window, cx);
        });

        self.sync_proposal_preview_tree(cx);
        self.home_section = HomeSection::DocumentProposal;
        cx.notify();
    }

    pub(crate) fn sync_proposal_preview_tree(&mut self, cx: &mut Context<Self>) {
        let labels = self.new_project_preview_labels();
        let items = crate::authoring::new_project_modal::build_new_project_preview_items(
            ProjectArchitecture::Hybrid,
            self.proposal_layout,
            &labels,
        );
        self.proposal_preview_tree.update(cx, |tree_state, cx| {
            tree_state.set_items(items, cx);
        });
    }

    pub(crate) fn prompt_proposal_parent_dir(
        &mut self,
        _: &gpui_kit::gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt_title = self.t(&LocalizedMessage::new(keys::PROPOSAL_CHANGE));
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt_title),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |shell, cx| {
                shell.proposal_parent_dir = path;
                cx.notify();
            });
        })
        .detach();
    }

    fn connected_proposal_agent_label(&self) -> Option<String> {
        let kind = self
            .agent_panel
            .current_thread()
            .map(|t| t.kind.clone())
            .unwrap_or(ThreadKind::FolioAgent);

        match kind {
            ThreadKind::AcpAgent { id, name } => {
                let installed = self.agent_panel.installed_acp_ids.contains(&id)
                    || self.agent_panel.acp_registry.iter().any(|a| {
                        a.id == id
                            && folio_extensions::infrastructure::acp_registry::resolve_installed_acp_command(a)
                                .is_some()
                    });
                installed.then_some(name)
            }
            ThreadKind::ExternalAgent { command, name } => self
                .agent_panel
                .external_agents
                .iter()
                .any(|a| a.command == command && a.installed)
                .then_some(name),
            ThreadKind::FolioAgent => {
                let provider = self.config.agent.provider.trim();
                let has_creds = !provider.is_empty()
                    && (provider.eq_ignore_ascii_case("ollama")
                        || self
                            .config
                            .agent
                            .api_key
                            .as_deref()
                            .is_some_and(|k| !k.trim().is_empty()));
                has_creds.then(|| "Folio AI".to_owned())
            }
            ThreadKind::Terminal => None,
        }
    }

    pub(crate) fn accept_document_proposal(
        &mut self,
        with_agent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_name = self.proposal_name_input.read(cx).value().trim().to_owned();
        let project_name = if raw_name.is_empty() {
            unique_project_dir_name(
                &self.proposal_parent_dir,
                &slugify_prompt_project(&self.proposal_prompt_text),
            )
        } else {
            raw_name
        };
        let preset = self
            .available_style_packs
            .iter()
            .find(|p| p.id == self.proposal_preset_id)
            .or_else(|| self.available_style_packs.first())
            .cloned()
            .unwrap_or_else(|| StylePreset {
                id: "default".to_owned(),
                label: "Default".to_owned(),
                style_typ_source: None,
                paper: "a4".to_owned(),
                margin: "normal".to_owned(),
            });

        match folio_authoring::workspace::scaffold_preset_project(
            &self.proposal_parent_dir,
            &project_name,
            &preset,
            self.proposal_language,
            self.proposal_layout,
            true,
        ) {
            Ok(result) => {
                self.new_project_preset_id = preset.id.clone();
                self.new_project_layout = self.proposal_layout;
                self.new_project_parent_dir = self.proposal_parent_dir.clone();
                self.proposal_error = None;
                let prompt_to_send = self.proposal_prompt_text.clone();

                self.load_workspace(&result.root, window, cx);
                self.open_document_path(&result.entry_file, window, cx);
                self.editor_workspace_mode = true;
                self.home_section = HomeSection::Compose;

                // Criterion 6: Associate the starting conversation with the new project and persist it.
                {
                    let thread = self.agent_panel.current_thread_mut();
                    thread.workspace_root = result.root.clone();
                    if !with_agent && !prompt_to_send.trim().is_empty() {
                        thread.entries.push(AgentChatEntry::User {
                            text: prompt_to_send.clone(),
                            files: Vec::new(),
                        });
                    }
                }
                self.persist_active_agent_thread();

                if with_agent {
                    self.agent_panel.open = true;
                    self.agent_prompt_input.update(cx, |state, cx| {
                        state.set_value(prompt_to_send, window, cx);
                    });
                    self.send_agent_prompt(window, cx);
                } else {
                    self.agent_prompt_input.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                    });
                }
                cx.notify();
            }
            Err(err) => {
                self.proposal_error = Some(err.to_string());
                cx.notify();
            }
        }
    }

}
