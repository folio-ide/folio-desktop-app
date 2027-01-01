//! Outcome and progress cards for the US069 clone flow.

use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};

impl FolioShell {
    pub(super) fn render_clone_progress(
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
            || title.clone(),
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

    pub(super) fn render_clone_auth_required(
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

    pub(super) fn render_clone_access_denied(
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

    pub(super) fn render_clone_failed(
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

    pub(super) fn render_clone_non_folio(&self, _repo_name: &str, cx: &mut Context<Self>) -> AnyElement {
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

    pub(super) fn render_clone_ready(&self, repo_name: &str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(SharedString::from(repo_name.to_owned())),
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
