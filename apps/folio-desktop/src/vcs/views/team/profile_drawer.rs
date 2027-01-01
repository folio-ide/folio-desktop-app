//! Contributor profile detail drawer with cached GitHub metadata,
//! `gpui-webview` (macOS/Windows/Linux X11), and native GPUI fallback (Linux Wayland).

use std::sync::Arc;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, px,
};

use super::render_avatar_circle;
use crate::avatars::{AvatarEntry, cached_remote_image_dimensions, normalize_email};
use crate::shell::FolioShell;
use crate::vcs::profiles::{
    CollaboratorSummary, GithubProfile, ProfileBlock, ProfileEntry, ProfileImage,
    parse_profile_readme_blocks,
};

impl FolioShell {
    /// Renders the contributor profile drawer, synchronizing WebView or native assets.
    pub(super) fn render_team_profile_drawer(
        &self,
        member: &CollaboratorSummary,
        drawer_w: f32,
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

        // Schedule WebView sync on the UI thread when WebView is not yet known to be unavailable.
        if self.team_webview_error.is_none()
            && let Some(profile) = loaded_profile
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

        let github_url = loaded_profile.map(|p| p.html_url.clone()).or_else(|| {
            member
                .github_username
                .as_deref()
                .map(|u| format!("https://github.com/{u}"))
        });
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
                            .children(
                                loaded_profile
                                    .is_some_and(|p| p.readme_markdown.is_some())
                                    .then(|| {
                                        let zoom_pct =
                                            format!("{}%", (self.team_profile_zoom * 100.0).round() as u32);
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap_0p5()
                                            .mr_1()
                                            .child(
                                                Button::new("team-profile-zoom-out")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(LucideIcon::Minus)
                                                    .tooltip("Zoom out")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.adjust_team_profile_zoom(-0.1, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("team-profile-zoom-reset")
                                                    .ghost()
                                                    .xsmall()
                                                    .label(zoom_pct)
                                                    .tooltip("Reset zoom (100%)")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.set_team_profile_zoom(1.0, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("team-profile-zoom-in")
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(LucideIcon::Plus)
                                                    .tooltip("Zoom in")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.adjust_team_profile_zoom(0.1, cx);
                                                    })),
                                            )
                                    }),
                            )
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

        let readme_area = self.render_profile_readme_body(profile_entry, drawer_w, window, cx);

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
        drawer_w: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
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

                self.render_native_profile_readme(markdown, &profile.login, drawer_w, window, cx)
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

    fn render_native_profile_readme(
        &self,
        markdown: &str,
        login: &str,
        drawer_w: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_dark = cx.theme().mode.is_dark();
        let blocks = parse_profile_readme_blocks(markdown, login, is_dark);
        let content_w = ((drawer_w - 36.0).clamp(260.0, 920.0) * self.team_profile_zoom as f32)
            .clamp(200.0, 1200.0);

        let mut pending_urls = Vec::new();
        for block in &blocks {
            if let ProfileBlock::ImageRow { images, .. } = block {
                for item in images {
                    if !self.markdown_image_cache.contains_key(&item.url) {
                        pending_urls.push(item.url.clone());
                    }
                }
            }
        }
        if !pending_urls.is_empty() {
            let this = cx.entity().downgrade();
            window.defer(cx, move |_, cx| {
                let _ = this.update(cx, |shell, cx| {
                    for url in pending_urls {
                        shell.ensure_markdown_image_loaded(&url, cx);
                    }
                });
            });
        }

        let mut content = div()
            .v_flex()
            .items_center()
            .gap_3()
            .w_full()
            .p_4();
        for (idx, block) in blocks.into_iter().enumerate() {
            match block {
                ProfileBlock::ImageRow { centered, images } => {
                    let frac_sum: f32 = images.iter().filter_map(|i| i.width_fraction).sum();
                    let all_have_frac = images.iter().all(|i| i.width_fraction.is_some());
                    let is_flush_strip = all_have_frac && images.len() > 2 && frac_sum >= 0.96;
                    let is_pair_row = all_have_frac && images.len() == 2 && frac_sum <= 1.0;

                    let mut row = div()
                        .w(px(content_w))
                        .flex_shrink_0()
                        .h_flex()
                        .items_center();

                    if is_flush_strip {
                        row = row.gap_0();
                    } else if is_pair_row {
                        row = row.justify_between();
                    } else {
                        row = row.flex_wrap().gap_1p5();
                        if centered {
                            row = row.justify_center();
                        }
                    }

                    for (img_idx, item) in images.into_iter().enumerate() {
                        row = row.child(self.render_profile_image(
                            item,
                            content_w,
                            is_flush_strip,
                            format!("team-img:{idx}:{img_idx}"),
                            cx,
                        ));
                    }
                    content = content.child(row);
                }
                ProfileBlock::Heading { level, text } => {
                    let mut heading = div()
                        .w(px(content_w))
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground);
                    heading = match level {
                        1 => heading.text_xl(),
                        2 => heading.text_lg(),
                        _ => heading.text_base(),
                    };
                    content = content.child(heading.child(text));
                }
                ProfileBlock::Paragraph { centered, text } => {
                    let mut p = div()
                        .w(px(content_w))
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(cx.theme().foreground);
                    if centered {
                        p = p.flex().justify_center();
                    }
                    content = content.child(p.child(text));
                }
                ProfileBlock::Rule => {
                    content = content.child(
                        div()
                            .w(px(content_w))
                            .flex_shrink_0()
                            .h_px()
                            .bg(cx.theme().border),
                    );
                }
            }
        }

        div()
            .id("team-native-readme-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(content)
            .into_any_element()
    }

    fn render_profile_image(
        &self,
        item: ProfileImage,
        content_w: f32,
        is_flush_strip: bool,
        id_str: String,
        cx: &Context<Self>,
    ) -> AnyElement {
        let cached = self
            .markdown_image_cache
            .get(&item.url)
            .and_then(|entry| match entry {
                AvatarEntry::Loaded(image) => Some(Arc::clone(image)),
                AvatarEntry::Loading | AvatarEntry::Missing => None,
            });

        let Some(image) = cached else {
            if !item.alt.trim().is_empty() {
                return div()
                    .px_2p5()
                    .py_1()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().secondary)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(item.alt)
                    .into_any_element();
            }
            return div().into_any_element();
        };

        let dims = cached_remote_image_dimensions(&item.url);
        let (target_w, target_h) = match (item.width_fraction, dims) {
            (Some(frac), Some((nat_w, nat_h))) => {
                let w = (content_w * frac).floor().max(16.0);
                let h = (w * (nat_h / nat_w)).max(16.0);
                (Some(w), Some(h))
            }
            (None, Some((nat_w, nat_h))) => {
                let w = nat_w.min(content_w).max(16.0);
                let h = (w * (nat_h / nat_w)).max(16.0);
                (Some(w), Some(h))
            }
            (Some(frac), None) => {
                let w = (content_w * frac).floor().max(16.0);
                (Some(w), None)
            }
            (None, None) => (None, None),
        };

        let mut picture = img(image).object_fit(ObjectFit::Contain);
        if let Some(w) = target_w {
            picture = picture.w(px(w));
        }
        if let Some(h) = target_h {
            picture = picture.h(px(h));
        }

        let mut wrapper = div().id(ElementId::Name(id_str.into())).flex_shrink_0();
        if let Some(w) = target_w {
            wrapper = wrapper.w(px(w));
        }
        if let Some(h) = target_h {
            wrapper = wrapper.h(px(h));
        } else if is_flush_strip {
            wrapper = wrapper.h(px(40.0));
        }
        if let Some(url) = item.link {
            wrapper = wrapper.cursor_pointer().on_click(move |_, _, cx| {
                cx.open_url(&url);
            });
        }
        wrapper.child(picture).into_any_element()
    }
}
