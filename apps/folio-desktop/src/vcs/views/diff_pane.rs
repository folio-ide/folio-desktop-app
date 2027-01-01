//! Active file diff pane for the VCS source control view.

use crate::shell::FolioShell;
use crate::vcs::panel::ActiveDiff;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::Diff;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_diff_pane(
        &self,
        active: &ActiveDiff,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = active.label.clone();
        let diff_kind = if active.staged {
            self.t(&LocalizedMessage::new(keys::GIT_DIFF_STAGED))
        } else {
            self.t(&LocalizedMessage::new(keys::GIT_DIFF_WORKING_TREE))
        };
        let last_commit_meta: Option<SharedString> = self.commit_graph.first().map(|row| {
            SharedString::from(format!(
                "{} · {} · {}",
                row.commit.author_name, row.commit.relative_date, row.commit.short_hash
            ))
        });
        let has_files = !self.diff_state.read(cx).files().is_empty();
        let body = if has_files {
            div()
                .size_full()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(
                    Diff::new(&self.diff_state)
                        .size_full()
                        .soft_wrap(true)
                        .sticky_header(false),
                )
                .into_any_element()
        } else {
            div()
                .size_full()
                .v_flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::GIT_DIFF_EMPTY)))
                .into_any_element()
        };

        div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .v_flex()
            .bg(cx.theme().background)
            .child(
                div()
                    .w_full()
                    .h(px(36.0))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(LucideIcon::GitBranch).xsmall())
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(cx.theme().radius)
                                    .bg(cx.theme().secondary)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(diff_kind),
                            )
                            .children(last_commit_meta.map(|meta| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(meta)
                            })),
                    )
                    .child(
                        Button::new("git-diff-close")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(Self::close_git_diff)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
    }
}
