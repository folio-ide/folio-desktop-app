//! Dedicated Source Control Studio view hosted in the main editor area so the
//! primary IDE sidebar and navigation remain visible at all times.

use std::sync::Arc;

use crate::avatars::{AvatarEntry, normalize_email};
use crate::shell::FolioShell;
use crate::vcs::CommitDiffStatus;
use crate::vcs::panel::{CommitDetailActions, CommitDetailLabels, render_commit_detail};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::diff::DiffMode;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::gpui::{
    AnyElement, App, Context, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window, div, px,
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

    /// Renders the full 2-column Source Control Studio inside the main editor area.
    pub(super) fn render_vcs_studio(&self, cx: &mut Context<Self>) -> AnyElement {
        let left_panel = self.render_source_control(cx).into_any_element();
        let right_panel = self
            .render_vcs_detail_if_active(cx)
            .unwrap_or_else(|| self.render_full_git_graph_view(cx).into_any_element());

        let split = h_resizable("vcs-studio-split")
            .child(
                resizable_panel()
                    .size(px(300.0))
                    .size_range(px(220.0)..px(480.0))
                    .child(left_panel),
            )
            .child(resizable_panel().child(right_panel));

        div()
            .size_full()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(split)
            .into_any_element()
    }
}
