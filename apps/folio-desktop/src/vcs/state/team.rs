//! State management for the VCS Team directory and cached GitHub profile WebView.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::gpui::{AppContext as _, ClickEvent, Context, Window};

use crate::shell::FolioShell;
use crate::vcs::profiles::{
    CollaboratorSummary, ProfileEntry, ReadmeTheme, fetch_github_profile_cached,
    launch_animated_profile_viewer, render_profile_readme_html,
};

fn hsla_to_hex(color: gpui_kit::gpui::Hsla) -> String {
    let rgb = color.to_rgb();
    let r = (rgb.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgb.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgb.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl FolioShell {
    /// Selects a collaborator in the Team tab and triggers cached GitHub profile loading.
    pub(crate) fn select_team_member(
        &mut self,
        member: CollaboratorSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ensure_avatar_loaded(&member.name, &member.email, cx);
        let username = member.github_username.clone();
        self.selected_team_member = Some(member);
        self.team_readme_webview_key = None;
        self.team_webview_error = None;
        if let Some(login) = username {
            self.fetch_github_profile(&login, false, cx);
            self.sync_team_readme_webview(&login, window, cx);
        }
        cx.notify();
    }

    /// Closes the Team member profile drawer.
    pub(crate) fn close_team_member(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_team_member = None;
        self.team_readme_webview_key = None;
        cx.notify();
    }

    /// Opens the selected contributor's README in a standalone native WebKitGTK window
    /// (used on Linux Wayland where `gpui-webview` cannot embed inside the main window).
    pub(crate) fn open_animated_team_profile(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(login) = self
            .selected_team_member
            .as_ref()
            .and_then(|m| m.github_username.clone())
        else {
            return;
        };
        let key = login.trim().to_ascii_lowercase();
        let Some(ProfileEntry::Loaded(profile)) = self.github_profile_cache.get(&key) else {
            return;
        };
        let Some(markdown) = profile.readme_markdown.as_deref() else {
            return;
        };
        let bg_hex = hsla_to_hex(cx.theme().background);
        let fg_hex = hsla_to_hex(cx.theme().foreground);
        let muted_hex = hsla_to_hex(cx.theme().muted_foreground);
        let border_hex = hsla_to_hex(cx.theme().border);
        let link_hex = hsla_to_hex(cx.theme().primary);
        let surface_hex = hsla_to_hex(cx.theme().secondary);
        let html = render_profile_readme_html(
            markdown,
            &profile.login,
            ReadmeTheme {
                bg: &bg_hex,
                fg: &fg_hex,
                muted: &muted_hex,
                border: &border_hex,
                link: &link_hex,
                surface: &surface_hex,
            },
        );
        let title = format!("@{} — GitHub Profile", profile.login);
        launch_animated_profile_viewer(&title, &html);
    }

    /// Forces a fresh network download for the currently selected contributor's GitHub profile.
    pub(crate) fn refresh_selected_team_profile(
        &mut self,
        _: &ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(login) = self
            .selected_team_member
            .as_ref()
            .and_then(|m| m.github_username.clone())
        else {
            return;
        };
        self.fetch_github_profile(&login, true, cx);
    }

    /// Fetches a GitHub profile (with disk TTL cache) unless already cached in memory.
    pub(crate) fn fetch_github_profile(
        &mut self,
        username: &str,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        let key = username.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        if !force_refresh && self.github_profile_cache.contains_key(&key) {
            return;
        }
        self.github_profile_cache
            .insert(key.clone(), ProfileEntry::Loading);
        let login_owned = username.to_owned();
        let task = cx
            .background_executor()
            .spawn(async move { fetch_github_profile_cached(&login_owned, force_refresh) });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let entry = result.map_or(ProfileEntry::Missing, ProfileEntry::Loaded);
                shell.github_profile_cache.insert(key, entry);
                shell.team_readme_webview_key = None;
                cx.notify();
            });
        })
        .detach();
    }

    /// Ensures the embedded `gpui-webview` displays the selected profile's README HTML.
    pub(crate) fn sync_team_readme_webview(
        &mut self,
        login: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = login.trim().to_ascii_lowercase();
        let Some(ProfileEntry::Loaded(profile)) = self.github_profile_cache.get(&key) else {
            return;
        };
        let Some(markdown) = profile.readme_markdown.clone() else {
            return;
        };
        let bg_hex = hsla_to_hex(cx.theme().background);
        let loaded_key = format!("{}:{}:{}", profile.login, bg_hex, markdown.len());
        if self.team_readme_webview_key.as_deref() == Some(loaded_key.as_str()) {
            return;
        }

        let fg_hex = hsla_to_hex(cx.theme().foreground);
        let muted_hex = hsla_to_hex(cx.theme().muted_foreground);
        let border_hex = hsla_to_hex(cx.theme().border);
        let link_hex = hsla_to_hex(cx.theme().primary);
        let surface_hex = hsla_to_hex(cx.theme().secondary);

        let html = render_profile_readme_html(
            &markdown,
            &profile.login,
            ReadmeTheme {
                bg: &bg_hex,
                fg: &fg_hex,
                muted: &muted_hex,
                border: &border_hex,
                link: &link_hex,
                surface: &surface_hex,
            },
        );

        if self.team_readme_webview.is_none() {
            let built = gpui_webview::WebView::build(wry::WebViewBuilder::new(), window, cx);
            match built {
                Ok(webview) => {
                    let entity = cx.new(|_| webview);
                    self.team_readme_webview = Some(entity);
                    self.team_webview_error = None;
                }
                Err(err) => {
                    self.team_webview_error = Some(err.to_string());
                    cx.notify();
                    return;
                }
            }
        }

        if let Some(entity) = &self.team_readme_webview {
            let handle = entity.read(cx).handle();
            let _ = handle.raw().load_html(&html);
            self.team_readme_webview_key = Some(loaded_key);
        }
    }
}
