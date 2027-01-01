//! Team / contributors directory view for the Source Control Studio.

mod profile_drawer;

use std::sync::Arc;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _};
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, px,
};

use crate::avatars::{AvatarEntry, normalize_email};
use crate::shell::FolioShell;
use crate::vcs::profiles::{CollaboratorSummary, build_collaborators};

pub(super) fn initials_for(name: &str) -> String {
    let mut parts = name.split_whitespace().filter(|p| !p.is_empty());
    let first = parts.next().and_then(|p| p.chars().next());
    let second = parts.next().and_then(|p| p.chars().next());
    match (first, second) {
        (Some(a), Some(b)) => format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase()),
        (Some(a), None) => a.to_ascii_uppercase().to_string(),
        _ => "?".to_owned(),
    }
}

pub(super) fn render_avatar_circle(
    name: &str,
    avatar: Option<Arc<gpui_kit::Image>>,
    size: f32,
    cx: &Context<FolioShell>,
) -> AnyElement {
    if let Some(image) = avatar {
        img(image)
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .object_fit(gpui_kit::gpui::ObjectFit::Cover)
            .flex_shrink_0()
            .into_any_element()
    } else {
        div()
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .flex_shrink_0()
            .bg(cx.theme().primary.opacity(0.16))
            .text_color(cx.theme().primary)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .justify_center()
            .child(initials_for(name))
            .into_any_element()
    }
}

impl FolioShell {
    /// Renders the Team tab with responsive contributor cards and an animated profile drawer.
    pub(crate) fn render_team_studio(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let collaborators = build_collaborators(&self.commit_graph);
        let metrics = crate::layout_metrics::LayoutMetrics::from_window(window);
        let avail_w =
            metrics.available_width(self.sidebar_open, self.agent_panel.open, 0.0, 320.0);
        let stack_vertical = avail_w < 960.0;

        let list_pane = self.render_team_list_pane(&collaborators, avail_w, cx);
        let has_selected = self.selected_team_member.is_some();

        let Some(selected) = self.selected_team_member.clone() else {
            return list_pane;
        };

        let motion = cx.theme().motion_tokens().clone();
        let sample = Presence::new("team-profile-drawer-motion", has_selected)
            .transition(Transition::new(motion.duration_fast).easing(motion.easing_move))
            .sample(window, cx);
        let progress = sample.progress.clamp(0.0, 1.0);
        let drawer_w = if stack_vertical {
            avail_w
        } else {
            (avail_w - 360.0).max(360.0)
        };
        let drawer = self.render_team_profile_drawer(&selected, drawer_w, window, cx);
        let animated_drawer = div().size_full().min_w_0().min_h_0().opacity(progress).child(drawer);

        if stack_vertical {
            v_resizable("team-studio-split-v")
                .child(
                    resizable_panel()
                        .size(px(280.0))
                        .size_range(px(180.0)..px(600.0))
                        .child(list_pane),
                )
                .child(
                    resizable_panel()
                        .size(px(420.0))
                        .size_range(px(240.0)..px(1200.0))
                        .child(animated_drawer),
                )
                .into_any_element()
        } else {
            h_resizable("team-studio-split-h")
                .child(
                    resizable_panel()
                        .size(px(360.0))
                        .size_range(px(260.0)..px(560.0))
                        .child(list_pane),
                )
                .child(
                    resizable_panel()
                        .size(px(640.0))
                        .size_range(px(360.0)..px(1800.0))
                        .child(animated_drawer),
                )
                .into_any_element()
        }
    }

    fn render_team_list_pane(
        &self,
        collaborators: &[CollaboratorSummary],
        avail_w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = self.t(&LocalizedMessage::new(keys::GIT_TEAM_TITLE));
        let count_label = self.t(
            &LocalizedMessage::new(keys::GIT_TEAM_COUNT)
                .with_arg("count", collaborators.len().to_string()),
        );

        let body = if collaborators.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::GIT_TEAM_EMPTY)))
                .into_any_element()
        } else {
            let mut list = div().v_flex().gap_2().p_3().w_full();
            for member in collaborators {
                let is_selected = self
                    .selected_team_member
                    .as_ref()
                    .is_some_and(|s| s.email == member.email);
                let avatar = self
                    .avatar_cache
                    .get(&normalize_email(&member.email))
                    .and_then(|entry| match entry {
                        AvatarEntry::Loaded(img) => Some(Arc::clone(img)),
                        AvatarEntry::Loading | AvatarEntry::Missing => None,
                    });
                let commits_label = self.t(
                    &LocalizedMessage::new(keys::GIT_TEAM_COMMITS)
                        .with_arg("count", member.commit_count.to_string()),
                );
                let handle_label = member
                    .github_username
                    .as_deref()
                    .map(|u| SharedString::from(format!("@{u}")));
                let card_member = member.clone();
                let card_id = ElementId::Name(format!("team-member:{}", member.email).into());
                let show_subject = avail_w >= 680.0;

                list = list.child(
                    div()
                        .id(card_id)
                        .w_full()
                        .h_flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py_2p5()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(if is_selected {
                            cx.theme().primary
                        } else {
                            cx.theme().border
                        })
                        .bg(if is_selected {
                            cx.theme().secondary
                        } else {
                            cx.theme().background
                        })
                        .cursor_pointer()
                        .hover(|s| s.bg(cx.theme().secondary))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_team_member(card_member.clone(), window, cx);
                        }))
                        .child(render_avatar_circle(&member.name, avatar, 38.0, cx))
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(member.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .flex_shrink_0()
                                                .child(commits_label),
                                        ),
                                )
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .gap_2()
                                        .children(handle_label.map(|h| {
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().primary)
                                                .truncate()
                                                .child(h)
                                        }))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .flex_shrink_0()
                                                .child(member.last_commit_date.clone()),
                                        ),
                                )
                                .children(show_subject.then(|| {
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate()
                                        .child(member.last_commit_subject.clone())
                                })),
                        ),
                );
            }
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(list)
                .into_any_element()
        };

        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .v_flex()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(count_label),
                    ),
            )
            .child(body)
            .into_any_element()
    }
}
