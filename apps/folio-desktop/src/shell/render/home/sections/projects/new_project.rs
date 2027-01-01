use super::super::super::super::*;
use folio_settings::i18n::locales::keys;
use gpui_kit::gpui::AnyElement;

impl FolioShell {
    pub(in crate::shell::render::home) fn render_home_new_project(
        &self,
        max_w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name_value = self.new_project_name_input.read(cx).value().to_string();
        let labels = NewProjectLabels {
            title: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TITLE)),
            subtitle: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_SUBTITLE)),
            name_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_NAME)),
            location_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_LOCATION)),
            browse_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_BROWSE)),
            format_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_FORMAT_LABEL)),
            style_pack_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_STYLE_PACK_LABEL)),
            language_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_LANGUAGE_LABEL)),
            structure_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_STRUCTURE_LABEL)),
            preview_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_PREVIEW)),
            preview_hint: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_PREVIEW_HINT)),
            init_git_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_INIT_GIT)),
            git_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_GIT_DESC)),
            create_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_CREATE)),
            cancel_label: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_CANCEL)),
            arch_hybrid_title: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_HYBRID_TITLE)),
            arch_hybrid_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_HYBRID_DESC)),
            arch_native_title: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_NATIVE_TITLE)),
            arch_native_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_NATIVE_DESC)),
            arch_dual_title: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_DUAL_TITLE)),
            arch_dual_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_ARCH_DUAL_DESC)),
            layout_academic_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_LAYOUT_ACADEMIC_DESC)),
            layout_simple_desc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_LAYOUT_SIMPLE_DESC)),
        };

        let view_state = NewProjectViewState {
            name_input: &self.new_project_name_input,
            name_value: &name_value,
            parent_dir: &self.new_project_parent_dir,
            architecture: self.new_project_architecture,
            style_packs: &self.available_style_packs,
            selected_preset_id: &self.new_project_preset_id,
            language: self.new_project_language,
            layout: self.new_project_layout,
            init_git: self.new_project_init_git,
            preview_tree: &self.new_project_preview_tree,
            error: self.new_project_error.as_deref(),
        };

        let this_for_arch = cx.entity();
        let this_for_preset = cx.entity();
        let this_for_lang = cx.entity();
        let this_for_layout = cx.entity();
        let actions = NewProjectActions {
            select_architecture: Box::new(move |arch, _, cx| {
                this_for_arch.update(cx, |shell, cx| {
                    shell.new_project_architecture = arch;
                    shell.new_project_template_id = match arch {
                        folio_authoring::workspace::ProjectArchitecture::Native => {
                            "typst".to_owned()
                        }
                        folio_authoring::workspace::ProjectArchitecture::Dual
                        | folio_authoring::workspace::ProjectArchitecture::Hybrid => {
                            "pandoc-typst".to_owned()
                        }
                    };
                    shell.new_project_error = None;
                    shell.sync_new_project_preview_tree(cx);
                    cx.notify();
                });
            }),
            select_preset: Box::new(move |id, _, cx| {
                this_for_preset.update(cx, |shell, cx| {
                    shell.new_project_preset_id = id;
                    cx.notify();
                });
            }),
            select_language: Box::new(move |lang, _, cx| {
                this_for_lang.update(cx, |shell, cx| {
                    shell.new_project_language = lang;
                    cx.notify();
                });
            }),
            select_layout: Box::new(move |layout, _, cx| {
                this_for_layout.update(cx, |shell, cx| {
                    shell.new_project_layout = layout;
                    shell.sync_new_project_preview_tree(cx);
                    cx.notify();
                });
            }),
            browse: cx.listener(Self::browse_new_project_dir),
            create: cx.listener(Self::create_new_project),
            close: cx.listener(Self::close_new_project_modal),
            key_down: cx.listener(Self::on_new_project_key_down),
            toggle_git: cx.listener(|this, checked: &bool, _, cx| {
                this.new_project_init_git = *checked;
                cx.notify();
            }),
        };

        render_new_project_page(&view_state, &labels, actions, max_w, cx).into_any_element()
    }

    pub(crate) fn new_project_preview_labels(
        &self,
    ) -> crate::authoring::new_project_modal::NewProjectPreviewLabels {
        crate::authoring::new_project_modal::NewProjectPreviewLabels {
            front_matter: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_FRONT_MATTER)),
            cover_page: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_COVER_PAGE)),
            chapters_per_file: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_CHAPTERS_PER_FILE)),
            intro: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_INTRO)),
            methods: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_METHODS)),
            markdown_doc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_MARKDOWN_DOC)),
            main_doc: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_MAIN_DOC)),
            centralized_styling: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_CENTRALIZED_STYLING)),
            typst_styles: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_TYPST_STYLES)),
            images_diagrams: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_IMAGES_DIAGRAMS)),
            bibliography: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_BIBLIOGRAPHY)),
            project_settings: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_PROJECT_SETTINGS)),
            typst_chapters: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_TYPST_CHAPTERS)),
            markdown_content: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_MARKDOWN_CONTENT)),
            markdown_entry: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_MARKDOWN_ENTRY)),
            print_edition: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_PRINT_EDITION)),
            typst_entry: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_TYPST_ENTRY)),
            shared_assets: self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TREE_SHARED_ASSETS)),
        }
    }

    pub(crate) fn sync_new_project_preview_tree(&mut self, cx: &mut Context<Self>) {
        let preview_labels = self.new_project_preview_labels();
        let items = crate::authoring::new_project_modal::build_new_project_preview_items(
            self.new_project_architecture,
            self.new_project_layout,
            &preview_labels,
        );
        self.new_project_preview_tree.update(cx, |tree_state, cx| {
            tree_state.set_items(items, cx);
        });
    }
}
