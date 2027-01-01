//! Presentation views for the VCS bounded context.

use crate::shell::FolioShell;
use crate::vcs::panel::GitSidebarTab;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Selectable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div,
};

impl FolioShell {
    pub(crate) fn render_git_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected_idx = match self.git_tab {
            GitSidebarTab::Changes => 0,
            GitSidebarTab::History => 1,
            GitSidebarTab::Graph => 2,
            GitSidebarTab::Charts => 3,
            GitSidebarTab::Team => 4,
        };
        let changes_label = self.t(&LocalizedMessage::new(keys::GIT_TAB_CHANGES));
        let history_label = self.t(&LocalizedMessage::new(keys::GIT_TAB_HISTORY));
        let graph_label = self.t(&LocalizedMessage::new(keys::GIT_TAB_GRAPH));
        let charts_label = self.t(&LocalizedMessage::new(keys::IDE_NAV_CHARTS));
        let team_label = self.t(&LocalizedMessage::new(keys::GIT_TAB_TEAM));

        TabBar::new("git-tabs")
            .underline()
            .selected_index(selected_idx)
            .on_click(cx.listener(|this, idx: &usize, window, cx| {
                if *idx != 4 {
                    this.hide_team_webview(cx);
                }
                match *idx {
                    0 => this.git_tab = GitSidebarTab::Changes,
                    1 => {
                        this.git_tab = GitSidebarTab::History;
                        this.refresh_git_status(window, cx);
                    }
                    2 => {
                        this.git_tab = GitSidebarTab::Graph;
                        this.refresh_git_status(window, cx);
                    }
                    3 => {
                        this.git_tab = GitSidebarTab::Charts;
                        this.refresh_git_status(window, cx);
                        this.refresh_repo_insights(cx);
                    }
                    4 => {
                        this.git_tab = GitSidebarTab::Team;
                        this.refresh_git_status(window, cx);
                    }
                    _ => {}
                }
                cx.notify();
            }))
            .child(Tab::new().label(changes_label))
            .child(Tab::new().label(history_label))
            .child(Tab::new().label(graph_label))
            .child(Tab::new().label(charts_label))
            .child(Tab::new().label(team_label))
    }

    /// Renders the VCS global toolbar actions (tree toggle, pull, push, refresh).
    pub(crate) fn render_git_actions(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let refresh_tooltip = self.t(&LocalizedMessage::new(keys::GIT_ACTION_REFRESH));
        div()
            .h_flex()
            .items_center()
            .gap_0p5()
            .child(
                Button::new("git-toggle-tree-view")
                    .ghost()
                    .xsmall()
                    .selected(self.git_tree_view)
                    .icon(LucideIcon::FolderTree)
                    .tooltip(if self.git_tree_view {
                        "Switch to Flat list"
                    } else {
                        "Switch to Tree view"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.git_tree_view = !this.git_tree_view;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("git-pull-action")
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::ArrowDown)
                    .tooltip("Git Pull")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.pull_git_changes(window, cx);
                    })),
            )
            .child(
                Button::new("git-push-action")
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::ArrowUp)
                    .tooltip("Git Push")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.push_git_changes(window, cx);
                    })),
            )
            .child(
                Button::new("git-refresh-status")
                    .ghost()
                    .xsmall()
                    .loading(self.git_refreshing)
                    .icon(LucideIcon::RefreshCw)
                    .tooltip(refresh_tooltip)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.refresh_git_status(window, cx);
                        cx.notify();
                    })),
            )
    }

    /// Renders the Changes pane (commit box + staged/working tree file lists).
    pub(crate) fn render_git_changes_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let commit_label = self.t(&LocalizedMessage::new(keys::GIT_ACTION_COMMIT));
        let body = match &self.git_status {
            None => div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::SHELL_STATUS_NO_BRANCH)))
                .into_any_element(),
            Some(status) if status.is_clean() => div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::GIT_CLEAN)))
                .into_any_element(),
            Some(status) => {
                let mut list = div().v_flex().gap_2().w_full();
                let staged: Vec<_> = status
                    .entries()
                    .iter()
                    .filter_map(|e| e.staged().map(|s| (e.path().to_path_buf(), s)))
                    .collect();
                let unstaged: Vec<_> = status
                    .entries()
                    .iter()
                    .filter_map(|e| e.unstaged().map(|s| (e.path().to_path_buf(), s)))
                    .collect();

                if !staged.is_empty() {
                    let heading = self.t(&LocalizedMessage::new(keys::GIT_SECTION_STAGED));
                    list = list.child(self.render_git_section(&heading, staged, true, cx));
                }
                if !unstaged.is_empty() {
                    let heading = self.t(&LocalizedMessage::new(keys::GIT_SECTION_CHANGES));
                    list = list.child(self.render_git_section(&heading, unstaged, false, cx));
                }
                list.into_any_element()
            }
        };

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .p_3()
            .gap_3()
            .overflow_hidden()
            .child(
                div()
                    .v_flex()
                    .gap_2()
                    .child(Input::new(&self.commit_input))
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div().flex_1().child(
                                    Button::new("git-commit-button")
                                        .primary()
                                        .small()
                                        .w_full()
                                        .label(commit_label)
                                        .on_click(cx.listener(Self::commit_git_changes)),
                                ),
                            )
                            .children(self.git_can_uncommit.then(|| {
                                Button::new("git-uncommit-button")
                                    .outline()
                                    .small()
                                    .label("Uncommit")
                                    .tooltip("Soft reset last commit (git reset --soft HEAD^)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.uncommit_last_git_commit(window, cx);
                                    }))
                            })),
                    ),
            )
            .child(
                div()
                    .id("git-status-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
    }
}
