use super::super::super::{FolioShell, SidebarMode};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};

impl FolioShell {
    #[allow(dead_code)]
    pub(crate) fn render_dock_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let explorer_active = self.sidebar_open && self.sidebar_mode == SidebarMode::Explorer;
        let git_active = self.sidebar_open && self.sidebar_mode == SidebarMode::SourceControl;
        let changes = self.git_change_count();
        let explorer_tooltip = self.t(&LocalizedMessage::new(keys::SHELL_EXPLORER_TITLE));
        let git_tooltip = self.t(&LocalizedMessage::new(keys::GIT_TITLE));

        let explorer_color = if explorer_active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };
        let git_color = if git_active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };

        let search_active = self.sidebar_open && self.sidebar_mode == SidebarMode::Search;
        let search_color = if search_active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };
        let search_tooltip = self.t(&LocalizedMessage::new(keys::SEARCH_TITLE));
        let settings_color = if self.settings_open {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };
        let settings_tooltip = self.t(&LocalizedMessage::new(keys::SETTINGS_TITLE));

        div()
            .w(px(38.0))
            .h_full()
            .v_flex()
            .items_center()
            .justify_between()
            .py_2()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("dock-rail-explorer")
                            .ghost()
                            .small()
                            .icon(Icon::new(LucideIcon::FolderTree).text_color(explorer_color))
                            .tooltip(explorer_tooltip)
                            .on_click(cx.listener(Self::show_explorer)),
                    )
                    .child(
                        Button::new("dock-rail-search")
                            .ghost()
                            .small()
                            .icon(Icon::new(LucideIcon::Search).text_color(search_color))
                            .tooltip(search_tooltip)
                            .on_click(cx.listener(Self::show_search)),
                    )
                    .child(
                        div()
                            .v_flex()
                            .items_center()
                            .child(
                                Button::new("dock-rail-git")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(LucideIcon::GitBranch).text_color(git_color))
                                    .tooltip(git_tooltip)
                                    .on_click(cx.listener(Self::toggle_git_view)),
                            )
                            .children((changes > 0).then(|| {
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().primary)
                                    .child(changes.to_string())
                            })),
                    ),
            )
            .child(
                Button::new("dock-rail-settings")
                    .ghost()
                    .small()
                    .icon(Icon::new(LucideIcon::Settings).text_color(settings_color))
                    .tooltip(settings_tooltip)
                    .on_click(cx.listener(Self::toggle_settings)),
            )
    }

}
