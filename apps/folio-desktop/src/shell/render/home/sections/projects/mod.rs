mod actions;
mod clone_dialog;
mod featured;
mod list;
mod new_project;
mod thumbnails;

use super::super::super::*;
use super::render_section_header;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement as _;

impl FolioShell {
    pub(in crate::shell::render::home) fn render_home_projects(
        &self,
        max_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = self.t(&LocalizedMessage::new(keys::HOME_NAV_PROJECTS));
        let empty = self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_EMPTY));
        let open_label = self.t(&LocalizedMessage::new(keys::HOME_QUICK_OPEN_FOLDER));
        let new_label = self.t(&LocalizedMessage::new(keys::HOME_QUICK_NEW_PROJECT));
        let recents = self.config.general.recent_workspaces.clone();

        let actions = div()
            .h_flex()
            .gap_2()
            .child(
                Button::new("home-projects-convert")
                    .outline()
                    .small()
                    .icon(Icon::new(LucideIcon::FolderSync).small())
                    .label(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_IMPORT_FOLDER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_convert_folder_view(cx);
                    })),
            )
            .child(
                Button::new("home-projects-clone")
                    .outline()
                    .small()
                    .icon(Icon::new(LucideIcon::GitBranch).small())
                    .label(self.t(&LocalizedMessage::new(keys::HOME_CLONE_REPO_BTN)))
                    .on_click(cx.listener(Self::open_clone_dialog)),
            )
            .child(
                Button::new("home-projects-open")
                    .outline()
                    .small()
                    .icon(IconName::FolderOpen)
                    .label(open_label)
                    .on_click(cx.listener(Self::prompt_open_folder)),
            )
            .child(
                Button::new("home-projects-new")
                    .primary()
                    .small()
                    .icon(IconName::Plus)
                    .label(new_label)
                    .on_click(cx.listener(Self::open_new_project_modal)),
            );

        let featured_path = self
            .home_selected_project
            .clone()
            .or_else(|| recents.first().cloned())
            .filter(|p| p.exists());
        let featured_card = featured_path
            .as_deref()
            .map(|p| self.render_continue_where_left_off_card(p, cx));
        let body_section = if recents.is_empty() {
            self.render_projects_empty_guide(cx).into_any_element()
        } else {
            self.render_projects_table(&recents, &empty, cx)
                .into_any_element()
        };

        let list = div()
            .id("home-projects-scroll")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .v_flex()
            .gap_4()
            .when_some(featured_card, gpui_kit::gpui::ParentElement::child)
            .child(body_section);

        div()
            .relative()
            .w_full()
            .max_w(px(max_w))
            .h_full()
            .min_h_0()
            .v_flex()
            .gap_4()
            .child(render_section_header(title, actions, cx))
            .child(list)
            .children(self.render_clone_overlay(cx))
    }
}
