//! Branch switcher popover view for the VCS bounded context.

use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use folio_vcs::BranchInfo;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_branch_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.branch_query.trim().to_owned();
        let query_lower = query.to_lowercase();
        let empty_label = self.t(&LocalizedMessage::new(keys::GIT_BRANCH_EMPTY));

        let matches: Vec<BranchInfo> = self
            .branches
            .iter()
            .filter(|b| query_lower.is_empty() || b.name.to_lowercase().contains(&query_lower))
            .cloned()
            .collect();
        let exact_exists = self.branches.iter().any(|b| b.name == query);

        let mut list = div().v_flex().gap_1().w_full().py_1();
        if !query.is_empty() && !exact_exists {
            let create_name = query.clone();
            let create_label = self
                .t(&LocalizedMessage::new(keys::GIT_BRANCH_CREATE).with_arg("name", query.clone()));
            list = list.child(
                div()
                    .id("branch-create-new")
                    .w_full()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(cx.theme().radius)
                    .text_sm()
                    .text_color(cx.theme().primary)
                    .cursor_pointer()
                    .hover(|style| style.bg(cx.theme().secondary))
                    .child(Icon::new(IconName::Plus).xsmall())
                    .child(create_label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.create_new_branch(&create_name, window, cx);
                    })),
            );
        }

        if matches.is_empty() && query.is_empty() {
            list = list.child(
                div()
                    .px_3()
                    .py_3()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(empty_label),
            );
        } else {
            for branch in matches {
                let name = branch.name.clone();
                let row_id = ElementId::Name(format!("branch-item:{name}").into());
                list = list.child(
                    div()
                        .id(row_id)
                        .w_full()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .text_sm()
                        .text_color(cx.theme().foreground)
                        .cursor_pointer()
                        .hover(|style| style.bg(cx.theme().secondary))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .flex_1()
                                .child(Icon::new(LucideIcon::GitBranch).xsmall())
                                .child(
                                    div()
                                        .truncate()
                                        .text_color(if branch.is_remote {
                                            cx.theme().muted_foreground
                                        } else {
                                            cx.theme().foreground
                                        })
                                        .child(SharedString::from(branch.name)),
                                ),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1p5()
                                .children(branch.is_remote.then(|| {
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Remote")
                                }))
                                .children(
                                    branch
                                        .is_current
                                        .then(|| Icon::new(IconName::Check).xsmall()),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.switch_to_branch(&name, window, cx);
                        })),
                );
            }
        }

        div()
            .id("branch-switcher-backdrop")
            .size_full()
            .absolute()
            .top_0()
            .left_0()
            .on_key_down(cx.listener(Self::on_branch_key_down))
            .on_click(cx.listener(Self::close_branch_switcher))
            .child(
                div()
                    .id("branch-switcher-surface")
                    .absolute()
                    .top(px(36.0))
                    .left(px(140.0))
                    .w(px(320.0))
                    .v_flex()
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(cx.theme().radius_lg)
                    .shadow_lg()
                    .overflow_hidden()
                    .p_2()
                    .gap_1()
                    .on_click(|_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(Input::new(&self.branch_input))
                    .child(list),
            )
    }
}
