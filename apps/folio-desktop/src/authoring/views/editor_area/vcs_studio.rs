//! Dedicated full-width Source Control Studio hosted in the main editor area.
//!
//! Keeps the primary IDE sidebar visible while placing global VCS actions and the
//! horizontal underline `TabBar` across the top so each tab (`Changes`, `History`,
//! `Graph`, `Charts`) uses the full workspace cleanly.

use std::sync::Arc;

use crate::avatars::{AvatarEntry, normalize_email};
use crate::shell::FolioShell;
use crate::vcs::CommitDiffStatus;
use crate::vcs::panel::{
    CommitDetailActions, CommitDetailLabels, GitSidebarTab, render_commit_detail,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::diff::DiffMode;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};

impl FolioShell {
    /// Renders the active VCS detail view (commit diff, uncommitted changes, or file diff).
    pub(super) fn render_vcs_detail_if_active(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(detail) = self.selected_commit.clone() {
            let large_diff_warning = match &self.commit_diff_status {
                CommitDiffStatus::LargeSkipped { size_label } => self.t(
                    &LocalizedMessage::new(keys::GIT_DIFF_LARGE_WARNING)
                        .with_arg("size", size_label.to_string()),
                ),
                _ => SharedString::default(),
            };
            let labels = CommitDetailLabels {
                files_heading: self.t(&LocalizedMessage::new(keys::GIT_COMMIT_FILES)),
                all_files: self.t(&LocalizedMessage::new(keys::GIT_COMMIT_ALL_FILES)),
                copy_hash_tooltip: self.t(&LocalizedMessage::new(keys::GIT_COMMIT_COPY_HASH)),
                mode_unified: self.t(&LocalizedMessage::new(keys::GIT_DIFF_MODE_UNIFIED)),
                mode_split: self.t(&LocalizedMessage::new(keys::GIT_DIFF_MODE_SPLIT)),
                empty_diff: self.t(&LocalizedMessage::new(keys::GIT_DIFF_EMPTY)),
                loading_diff: self.t(&LocalizedMessage::new(keys::GIT_DIFF_LOADING)),
                large_diff_warning,
                load_anyway: self.t(&LocalizedMessage::new(keys::GIT_DIFF_LOAD_ANYWAY)),
            };
            let selected_file = self.selected_commit_file.as_deref();
            let this_for_file = cx.entity();
            let this_for_mode = cx.entity();
            let actions = CommitDetailActions {
                select_file: move |file: Option<String>, _: &mut Window, cx: &mut App| {
                    this_for_file.update(cx, |this, cx| {
                        this.select_commit_file(file, cx);
                    });
                },
                set_mode: move |mode: DiffMode, _: &mut Window, cx: &mut App| {
                    this_for_mode.update(cx, |this, cx| {
                        this.set_diff_mode(mode, cx);
                    });
                },
                toggle_collapse: cx.listener(Self::toggle_commit_files_collapsed),
                load_large: cx.listener(Self::load_large_commit_diff),
                close: cx.listener(Self::close_commit_detail),
            };
            let author_avatar = self
                .avatar_cache
                .get(&normalize_email(&detail.summary.author_email))
                .and_then(|entry| match entry {
                    AvatarEntry::Loaded(img) => Some(Arc::clone(img)),
                    AvatarEntry::Loading | AvatarEntry::Missing => None,
                });
            return Some(
                render_commit_detail(
                    &detail,
                    author_avatar,
                    selected_file,
                    self.commit_files_collapsed,
                    &self.commit_diff_status,
                    &self.diff_state,
                    &labels,
                    actions,
                    cx,
                )
                .into_any_element(),
            );
        }
        if self.uncommitted_view_open {
            return Some(self.render_uncommitted_detail_view(cx).into_any_element());
        }
        if let Some(active_diff) = self.active_diff.clone() {
            return Some(self.render_diff_pane(&active_diff, cx).into_any_element());
        }
        None
    }

    fn render_vcs_empty_detail(&self, cx: &App) -> AnyElement {
        let message = match self.git_tab {
            GitSidebarTab::Changes => self.t(&LocalizedMessage::new(keys::GIT_DIFF_EMPTY)),
            _ => self.t(&LocalizedMessage::new(keys::GIT_HISTORY_EMPTY)),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(message)
            .into_any_element()
    }

    /// Renders the full-width Source Control Studio with top header, underline tabs,
    /// and a tailored body per tab while keeping the full Git Graph intact.
    pub(super) fn render_vcs_studio(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = self.t(&LocalizedMessage::new(keys::GIT_TITLE));

        let header = div()
            .w_full()
            .px_4()
            .pt_3()
            .v_flex()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary.opacity(0.35))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(LucideIcon::GitBranch)
                                    .small()
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(title),
                            ),
                    )
                    .child(self.render_git_actions(cx)),
            )
            .child(self.render_git_tabs(cx));

        let body: AnyElement = match self.git_tab {
            GitSidebarTab::Changes => {
                let left = self.render_git_changes_pane(cx).into_any_element();
                let right = self
                    .render_vcs_detail_if_active(cx)
                    .unwrap_or_else(|| self.render_vcs_empty_detail(cx));
                h_resizable("vcs-changes-split")
                    .child(
                        resizable_panel()
                            .size(px(320.0))
                            .size_range(px(240.0)..px(520.0))
                            .child(left),
                    )
                    .child(resizable_panel().child(right))
                    .into_any_element()
            }
            GitSidebarTab::History => {
                let left = div()
                    .id("vcs-history-scroll")
                    .size_full()
                    .bg(cx.theme().sidebar)
                    .border_r_1()
                    .border_color(cx.theme().border)
                    .p_3()
                    .overflow_y_scrollbar()
                    .child(self.render_git_history_list(cx))
                    .into_any_element();
                let right = self
                    .render_vcs_detail_if_active(cx)
                    .unwrap_or_else(|| self.render_vcs_empty_detail(cx));
                h_resizable("vcs-history-split")
                    .child(
                        resizable_panel()
                            .size(px(340.0))
                            .size_range(px(260.0)..px(560.0))
                            .child(left),
                    )
                    .child(resizable_panel().child(right))
                    .into_any_element()
            }
            GitSidebarTab::Graph => {
                let metrics = crate::layout_metrics::LayoutMetrics::from_window(window);
                let avail_w =
                    metrics.available_width(self.sidebar_open, self.agent_panel.open, 0.0, 320.0);
                let stack_vertical = avail_w < 1040.0;
                let detail = self.render_vcs_detail_if_active(cx);
                let has_detail = detail.is_some();
                let motion = cx.theme().motion_tokens().clone();
                let sample = Presence::new("vcs-graph-detail-motion", has_detail)
                    .transition(Transition::new(motion.duration_fast).easing(motion.easing_move))
                    .sample(window, cx);
                let progress = sample.progress.clamp(0.0, 1.0);
                let animating = sample.progress > 0.001 && sample.progress < 0.999;

                let target_w = (avail_w * 0.40).clamp(380.0, 680.0);
                let target_h = (metrics.viewport_h * 0.44).clamp(240.0, 460.0);
                let graph_avail_w = if has_detail && !stack_vertical {
                    (avail_w - target_w * progress).max(320.0)
                } else {
                    avail_w
                };
                let graph = self
                    .render_full_git_graph_view_sized(graph_avail_w, cx)
                    .into_any_element();

                if animating {
                    if stack_vertical {
                        let detail_h = target_h * progress;
                        let mut col = div()
                            .size_full()
                            .v_flex()
                            .overflow_hidden()
                            .child(div().flex_1().min_h_0().w_full().child(graph));
                        if let Some(d) = detail {
                            col = col.child(
                                div()
                                    .h(px(detail_h))
                                    .flex_shrink_0()
                                    .w_full()
                                    .opacity(progress)
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .overflow_hidden()
                                    .child(d),
                            );
                        } else {
                            col = col.child(
                                div()
                                    .h(px(detail_h))
                                    .flex_shrink_0()
                                    .w_full()
                                    .bg(cx.theme().background)
                                    .border_t_1()
                                    .border_color(cx.theme().border.opacity(progress)),
                            );
                        }
                        col.into_any_element()
                    } else {
                        let detail_w = target_w * progress;
                        let mut row = div()
                            .size_full()
                            .h_flex()
                            .overflow_hidden()
                            .child(div().flex_1().min_w_0().h_full().child(graph));
                        if let Some(d) = detail {
                            row = row.child(
                                div()
                                    .w(px(detail_w))
                                    .flex_shrink_0()
                                    .h_full()
                                    .opacity(progress)
                                    .border_l_1()
                                    .border_color(cx.theme().border)
                                    .overflow_hidden()
                                    .child(d),
                            );
                        } else {
                            row = row.child(
                                div()
                                    .w(px(detail_w))
                                    .flex_shrink_0()
                                    .h_full()
                                    .bg(cx.theme().background)
                                    .border_l_1()
                                    .border_color(cx.theme().border.opacity(progress)),
                            );
                        }
                        row.into_any_element()
                    }
                } else if let Some(d) = detail {
                    if stack_vertical {
                        v_resizable("vcs-graph-vsplit")
                            .child(resizable_panel().child(graph))
                            .child(
                                resizable_panel()
                                    .size(px(target_h))
                                    .size_range(px(180.0)..px((metrics.viewport_h * 0.7).max(260.0)))
                                    .child(d),
                            )
                            .into_any_element()
                    } else {
                        let min_w = (avail_w * 0.28).max(320.0);
                        let max_w = (avail_w * 0.62).max(min_w + 80.0);
                        h_resizable("vcs-graph-split")
                            .child(resizable_panel().child(graph))
                            .child(
                                resizable_panel()
                                    .size(px(target_w))
                                    .size_range(px(min_w)..px(max_w))
                                    .child(d),
                            )
                            .into_any_element()
                    }
                } else {
                    graph
                }
            }
            GitSidebarTab::Charts => div()
                .id("vcs-charts-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .p_6()
                .child(self.render_git_charts_tab(cx))
                .into_any_element(),
            GitSidebarTab::Team => self.render_team_studio(window, cx),
        };

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().overflow_hidden().child(body))
            .into_any_element()
    }
}
