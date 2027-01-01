//! US069 visual states & modal overlay for bringing/cloning a GitHub repository.

use crate::shell::FolioShell;
use crate::vcs::state::ClonePhase;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div, px,
};

impl FolioShell {
    /// Renders the active US069 clone overlay/notification card when `clone_state.is_active()`.
    pub(super) fn render_clone_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.clone_state.is_active() {
            return None;
        }
        let body: AnyElement = match &self.clone_state.phase {
            ClonePhase::Idle => return None,
            ClonePhase::Form {
                collision_suggestion,
                inline_error,
            } => self.render_clone_form(collision_suggestion.as_deref(), inline_error.as_deref(), cx),
            ClonePhase::Cloning {
                repo_name,
                progress,
            } => self.render_clone_progress(repo_name, progress.as_ref(), cx),
            ClonePhase::AuthRequired { repo_name, message } => {
                self.render_clone_auth_required(repo_name, message, cx)
            }
            ClonePhase::AccessDenied { repo_name, message } => {
                self.render_clone_access_denied(repo_name, message, cx)
            }
            ClonePhase::Failed {
                repo_name,
                message,
                is_network,
            } => self.render_clone_failed(repo_name, message, *is_network, cx),
            ClonePhase::NonFolioProject { repo_name, .. } => {
                self.render_clone_non_folio(repo_name, cx)
            }
            ClonePhase::ReadyToOpen { repo_name, .. } => {
                self.render_clone_ready(repo_name, cx)
            }
        };

        Some(
            div()
                .id("clone-repo-backdrop")
                .absolute()
                .inset_0()
                .bg(cx.theme().background.opacity(0.65))
                .flex()
                .items_center()
                .justify_center()
                .p_6()
                .child(
                    div()
                        .w_full()
                        .max_w(px(520.0))
                        .p_5()
                        .rounded(cx.theme().radius_lg)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().popover)
                        .shadow_lg()
                        .v_flex()
                        .gap_4()
                        .child(body),
                )
                .into_any_element(),
        )
    }

    fn render_clone_form(
        &self,
        collision_suggestion: Option<&str>,
        inline_error: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dest_text = self
            .clone_state
            .dest_parent
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let suggested = collision_suggestion.map(str::to_owned);

        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(self.t(&LocalizedMessage::new(keys::CLONE_DIALOG_TITLE))),
                    )
                    .child(
                        Button::new("clone-close-x")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_clone_dialog(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_DIALOG_SUBTITLE))),
            )
            .children(self.clone_state.url_input.as_ref().map(|input| {
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground)
                            .child(self.t(&LocalizedMessage::new(keys::CLONE_URL_LABEL))),
                    )
                    .child(Input::new(input).small())
            }))
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().foreground)
                            .child(self.t(&LocalizedMessage::new(keys::CLONE_DEST_LABEL))),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded(cx.theme().radius)
                                    .border_1()
                                    .border_color(if inline_error.is_some() {
                                        cx.theme().danger
                                    } else {
                                        cx.theme().border
                                    })
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(dest_text),
                            )
                            .child(
                                Button::new("clone-pick-dest")
                                    .outline()
                                    .small()
                                    .label(self.t(&LocalizedMessage::new(keys::CLONE_CHOOSE_LOCATION)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_clone_parent_dir(cx);
                                    })),
                            ),
                    ),
            )
            .children(inline_error.map(|err| {
                div()
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(err.to_owned()))
            }))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .children(suggested.map(|name| {
                        let label = self.t(
                            &LocalizedMessage::new(keys::CLONE_USE_SUGGESTION)
                                .with_arg("name", name.clone()),
                        );
                        Button::new("clone-use-suggestion")
                            .outline()
                            .small()
                            .label(label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.use_suggested_clone_name(name.clone(), window, cx);
                            }))
                    }))
                    .child(
                        Button::new("clone-cancel-form")
                            .ghost()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_CANCEL_BTN)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_clone_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("clone-submit-btn")
                            .primary()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_START_BTN)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.start_clone(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_progress(
        &self,
        repo_name: &str,
        progress: Option<&folio_vcs::CloneProgress>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pct = progress.map_or(8.0_f32, |p| f32::from(p.percent).max(5.0));
        let title = self.t(
            &LocalizedMessage::new(keys::CLONE_PROGRESS_TITLE)
                .with_arg("name", repo_name.to_owned()),
        );
        let subtitle = progress.map_or_else(
            || SharedString::from("Starting git clone…"),
            |p| {
                self.t(
                    &LocalizedMessage::new(keys::CLONE_PROGRESS_COUNT)
                        .with_arg("received", p.received.to_string())
                        .with_arg("total", p.total.to_string())
                        .with_arg("pct", p.percent.to_string()),
                )
            },
        );
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::Download)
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
            .child(Progress::new("clone-progress-bar").value(pct))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(subtitle),
                    )
                    .child(
                        Button::new("clone-cancel-running")
                            .outline()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_CANCEL_BTN)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_clone(cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_auth_required(
        &self,
        _repo_name: &str,
        message: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_AUTH_TITLE))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_AUTH_DESC))),
            )
            .child(
                div()
                    .p_2p5()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().secondary.opacity(0.5))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(SharedString::from(message.to_owned())),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("clone-auth-cancel")
                            .ghost()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_CANCEL_BTN)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_clone_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("clone-auth-open-gh")
                            .primary()
                            .small()
                            .icon(LucideIcon::ExternalLink)
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_AUTH_OPEN_GITHUB)))
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.open_url("https://github.com/login");
                            })),
                    )
                    .child(
                        Button::new("clone-auth-retry")
                            .outline()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_RETRY_BTN)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.retry_clone(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_access_denied(
        &self,
        _repo_name: &str,
        message: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .p_3()
            .rounded(cx.theme().radius)
            .bg(cx.theme().danger.opacity(0.08))
            .border_1()
            .border_color(cx.theme().danger.opacity(0.35))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().danger)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_ACCESS_DENIED_TITLE))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_ACCESS_DENIED_DESC))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(SharedString::from(message.to_owned())),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("clone-denied-close")
                            .ghost()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_CANCEL_BTN)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_clone_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("clone-switch-account")
                            .outline()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_SWITCH_ACCOUNT)))
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.open_url("https://github.com/login");
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_failed(
        &self,
        _repo_name: &str,
        message: &str,
        is_network: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let desc = if is_network {
            self.t(&LocalizedMessage::new(keys::CLONE_ERROR_NETWORK))
        } else {
            SharedString::from(message.to_owned())
        };
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::CircleX)
                            .small()
                            .text_color(cx.theme().danger),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(self.t(&LocalizedMessage::new(keys::CLONE_ERROR_TITLE))),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(desc),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("clone-failed-close")
                            .ghost()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_CANCEL_BTN)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_clone_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("clone-failed-retry")
                            .outline()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_RETRY_BTN)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.retry_clone(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_non_folio(&self, _repo_name: &str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_NON_FOLIO_TITLE))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(&LocalizedMessage::new(keys::CLONE_NON_FOLIO_DESC))),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("clone-open-raw")
                            .ghost()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_NON_FOLIO_OPEN)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_cloned_as_is(window, cx);
                            })),
                    )
                    .child(
                        Button::new("clone-adapt-style")
                            .primary()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::CLONE_NON_FOLIO_ADAPT)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adapt_cloned_to_style(cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_clone_ready(&self, repo_name: &str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(format!("{repo_name} ready")),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("clone-ready-open")
                            .primary()
                            .small()
                            .label(self.t(&LocalizedMessage::new(keys::HOME_QUICK_OPEN_FOLDER)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_cloned_as_is(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
