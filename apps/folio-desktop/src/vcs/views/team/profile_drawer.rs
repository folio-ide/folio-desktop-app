//! Contributor profile detail drawer with cached GitHub metadata and `gpui-webview` README.

use std::sync::Arc;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div,
};

use super::render_avatar_circle;
use crate::avatars::{AvatarEntry, normalize_email};
use crate::shell::FolioShell;
use crate::vcs::profiles::{CollaboratorSummary, GithubProfile, ProfileEntry};

impl FolioShell {
    /// Renders the contributor profile drawer, synchronizing the embedded WebView README.
    pub(super) fn render_team_profile_drawer(
        &self,
        member: &CollaboratorSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let avatar = self
            .avatar_cache
            .get(&normalize_email(&member.email))
            .and_then(|entry| match entry {
                AvatarEntry::Loaded(img) => Some(Arc::clone(img)),
                AvatarEntry::Loading | AvatarEntry::Missing => None,
            });
        let profile_entry = member
            .github_username
            .as_deref()
            .and_then(|u| self.github_profile_cache.get(&u.trim().to_ascii_lowercase()));

        let loaded_profile = match profile_entry {
            Some(ProfileEntry::Loaded(profile)) => Some(profile),
            _ => None,
        };

        // Schedule WebView sync on the UI thread when a loaded README isn't mounted yet.
        if let Some(profile) = loaded_profile
            && profile.readme_markdown.is_some()
        {
            let login_to_sync = profile.login.clone();
            let this = cx.entity().downgrade();
            let current_key = self.team_readme_webview_key.clone();
            if current_key
                .as_deref()
                .is_none_or(|k| !k.starts_with(&format!("{}:", profile.login)))
            {
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |shell, cx| {
                        shell.sync_team_readme_webview(&login_to_sync, window, cx);
                    });
                });
            }
        }

        let github_url = loaded_profile
            .map(|p| p.html_url.clone())
            .or_else(|| member.github_username.as_deref().map(|u| format!("https://github.com/{u}")));
        let display_name = loaded_profile
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| member.name.clone());
        let is_loading = matches!(profile_entry, Some(ProfileEntry::Loading));
        let commits_label = self.t(
            &LocalizedMessage::new(keys::GIT_TEAM_COMMITS)
                .with_arg("count", member.commit_count.to_string()),
        );

        let header = div()
            .w_full()
            .v_flex()
            .gap_3()
            .p_4()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .min_w_0()
                            .flex_1()
                            .child(render_avatar_circle(&display_name, avatar, 52.0, cx))
                            .child(
                                div()
                                    .v_flex()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(display_name),
                                    )
                                    .children(member.github_username.as_deref().map(|u| {
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().primary)
                                            .child(format!("@{u}"))
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(member.email.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .children(member.github_username.as_ref().map(|_| {
                                Button::new("team-profile-refresh")
                                    .ghost()
                                    .xsmall()
                                    .loading(is_loading)
                                    .icon(LucideIcon::RefreshCw)
                                    .tooltip(self.t(&LocalizedMessage::new(keys::GIT_TEAM_REFRESH)))
                                    .on_click(cx.listener(Self::refresh_selected_team_profile))
                            }))
                            .children(github_url.map(|url| {
                                Button::new("team-profile-open-github")
                                    .outline()
                                    .xsmall()
                                    .icon(LucideIcon::ExternalLink)
                                    .label(
                                        self.t(&LocalizedMessage::new(keys::GIT_TEAM_OPEN_GITHUB)),
                                    )
                                    .on_click(move |_, _, cx| {
                                        cx.open_url(&url);
                                    })
                            }))
                            .child(
                                Button::new("team-profile-close")
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Close)
                                    .on_click(cx.listener(Self::close_team_member)),
                            ),
                    ),
            )
            .children(loaded_profile.and_then(|p| p.bio.clone()).map(|bio| {
                div()
                    .text_sm()
                    .text_color(cx.theme().foreground)
                    .child(bio)
            }))
            .child(self.render_profile_meta_row(member, loaded_profile, commits_label, cx));

        let readme_area = self.render_profile_readme_body(profile_entry, cx);

        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .v_flex()
            .bg(cx.theme().background)
            .child(header)
            .child(readme_area)
            .into_any_element()
    }

    fn render_profile_meta_row(
        &self,
        member: &CollaboratorSummary,
        profile: Option<&GithubProfile>,
        commits_label: SharedString,
        cx: &Context<Self>,
    ) -> AnyElement {
        let mut row = div().h_flex().flex_wrap().items_center().gap_3().text_xs();
        row = row.child(
            div()
                .text_color(cx.theme().foreground)
                .font_weight(FontWeight::MEDIUM)
                .child(commits_label),
        );
        row = row.child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "{}: {}",
                    self.t(&LocalizedMessage::new(keys::GIT_TEAM_LAST_COMMIT)),
                    member.last_commit_date
                )),
        );
        if let Some(p) = profile {
            if let Some(company) = &p.company {
                row = row.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(company.clone()),
                );
            }
            if let Some(location) = &p.location {
                row = row.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(location.clone()),
                );
            }
            if p.followers > 0 {
                row = row.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            &LocalizedMessage::new(keys::GIT_TEAM_FOLLOWERS)
                                .with_arg("count", p.followers.to_string()),
                        )),
                );
            }
            if p.public_repos > 0 {
                row = row.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(
                            &LocalizedMessage::new(keys::GIT_TEAM_REPOS)
                                .with_arg("count", p.public_repos.to_string()),
                        )),
                );
            }
        }
        row.into_any_element()
    }

    fn render_profile_readme_body(
        &self,
        entry: Option<&ProfileEntry>,
        cx: &Context<Self>,
    ) -> AnyElement {
        match entry {
            Some(ProfileEntry::Loading) => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::GIT_TEAM_LOADING_PROFILE)))
                .into_any_element(),
            Some(ProfileEntry::Loaded(profile)) => {
                let Some(markdown) = &profile.readme_markdown else {
                    return div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(&LocalizedMessage::new(keys::GIT_TEAM_NO_README)))
                        .into_any_element();
                };

                if let Some(webview) = &self.team_readme_webview {
                    return div()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .child(webview.clone())
                        .into_any_element();
                }

                let notice = self.t(&LocalizedMessage::new(keys::GIT_TEAM_WEBVIEW_FALLBACK));
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_4()
                    .v_flex()
                    .gap_2()
                    .children(self.team_webview_error.is_some().then(|| {
                        div()
                            .px_3()
                            .py_2()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().secondary)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(notice)
                    }))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(markdown.clone()),
                    )
                    .into_any_element()
            }
            Some(ProfileEntry::Missing) | None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::GIT_TEAM_NO_README)))
                .into_any_element(),
        }
    }
}
