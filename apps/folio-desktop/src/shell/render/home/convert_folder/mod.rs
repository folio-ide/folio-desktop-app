mod render;
mod summary;

use folio_agent::application::guardrails::{
    WorkspaceGuardSnapshot, build_convert_folder_prompt,
};
use folio_agent::application::migration::scan_folder_for_conversion;
use folio_agent::infrastructure::skills::ensure_essential_folio_skills;
use folio_authoring::workspace::{
    DocumentLanguage, ProjectLayout, StylePreset, prepare_style_structure_in_folder,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::gpui::{Context, PathPromptOptions, Window};

use crate::shell::{FolioShell, HomeSection};

impl FolioShell {
    pub(crate) fn open_convert_folder_view(&mut self, cx: &mut Context<Self>) {
        self.convert_folder_offline_files.clear();
        if !self
            .available_style_packs
            .iter()
            .any(|p| p.id == self.convert_folder_preset_id)
            && let Some(first) = self.available_style_packs.first()
        {
            self.convert_folder_preset_id = first.id.clone();
        }
        self.home_section = HomeSection::ConvertFolder;
        cx.notify();
    }

    pub(crate) fn prompt_convert_folder_pick(
        &mut self,
        _: &gpui_kit::gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt_title = self.t(&LocalizedMessage::new(keys::CONVERT_FOLDER_CHOOSE));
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
            let scan = scan_folder_for_conversion(&path);
            let _ = this.update(cx, |shell, cx| {
                shell.convert_folder_path = Some(path);
                shell.convert_folder_scan = Some(scan);
                shell.convert_folder_offline_files.clear();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn delegate_convert_folder_to_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder_path) = self.convert_folder_path.clone() else {
            return;
        };
        let scan = self
            .convert_folder_scan
            .clone()
            .unwrap_or_else(|| scan_folder_for_conversion(&folder_path));
        let preset = self.selected_convert_preset();

        // Automatically install essential Folio skills (AGENTS.md, folio-project-migration,
        // folio-design-system, etc.) into the target folder before delegating to the agent.
        let _ = ensure_essential_folio_skills(&folder_path);

        self.external_agent_snapshot = Some(WorkspaceGuardSnapshot::capture(&folder_path));

        let lang_code = match self.convert_folder_language {
            DocumentLanguage::Es => "es",
            DocumentLanguage::En => "en",
        };
        let prompt = build_convert_folder_prompt(
            &preset.id,
            &preset.label,
            self.convert_folder_layout == ProjectLayout::Academic,
            lang_code,
            self.adapt_prompt_locale,
            &scan,
        );

        self.select_home_project(Some(folder_path), cx);
        self.agent_panel.active_skill = Some("folio-project-migration".to_owned());
        self.agent_prompt_input.update(cx, |state, cx| {
            state.set_value(prompt, window, cx);
        });
        self.home_section = HomeSection::Compose;
        cx.notify();
    }

    pub(crate) fn prepare_convert_folder_offline(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder_path) = self.convert_folder_path.clone() else {
            return;
        };
        let scan = self
            .convert_folder_scan
            .clone()
            .unwrap_or_else(|| scan_folder_for_conversion(&folder_path));
        let preset = self.selected_convert_preset();

        self.external_agent_snapshot = Some(WorkspaceGuardSnapshot::capture(&folder_path));

        match prepare_style_structure_in_folder(
            &folder_path,
            &preset,
            self.convert_folder_language,
            self.convert_folder_layout,
        ) {
            Ok(_) => {
                self.convert_folder_offline_files = scan.markdown_files.clone();
                self.convert_folder_scan = Some(scan_folder_for_conversion(&folder_path));
                let title = self.t(&LocalizedMessage::new(keys::CONVERT_OFFLINE_TITLE));
                let desc = self.t(&LocalizedMessage::new(keys::CONVERT_OFFLINE_DESC));
                window.push_notification(Notification::info(desc).title(title), cx);
            }
            Err(err) => {
                self.status_error = Some(err.to_string());
                window.push_notification(Notification::error(err.to_string()), cx);
            }
        }
        cx.notify();
    }

    fn selected_convert_preset(&self) -> StylePreset {
        self.available_style_packs
            .iter()
            .find(|p| p.id == self.convert_folder_preset_id)
            .or_else(|| self.available_style_packs.first())
            .cloned()
            .unwrap_or_else(|| StylePreset {
                id: "apa7".to_owned(),
                label: "APA 7".to_owned(),
                style_typ_source: None,
                paper: "letter".to_owned(),
                margin: "normal".to_owned(),
            })
    }

}
