//! Presentation views for the Agent bounded context.

use crate::icons::FolioIcon;
use crate::shell::FolioShell;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_extensions::infrastructure::acp_registry::{
    AcpCompatibility, AcpInstallStage, AcpRegistryAgent,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::marker::{Marker, MarkerContent, MarkerLoadingStyle};
use gpui_kit::component::progress::{Progress, ProgressCircle};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, App, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

pub(crate) fn render_acp_installing_indicator(
    id: impl Into<ElementId>,
    marker_id: impl Into<ElementId>,
    label: SharedString,
    cx: &App,
) -> AnyElement {
    div()
        .h_flex()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .py_1()
        .rounded(cx.theme().radius)
        .bg(cx.theme().primary.opacity(0.14))
        .text_xs()
        .text_color(cx.theme().primary)
        .child(
            ProgressCircle::new(id)
                .xsmall()
                .loading(true)
                .color(cx.theme().primary),
        )
        .child(
            Marker::new()
                .id(marker_id)
                .loading(true)
                .with_loading_style(MarkerLoadingStyle::Shimmer)
                .content(MarkerContent::new().text(label)),
        )
        .into_any_element()
}

pub(crate) fn format_acp_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

pub(crate) fn acp_install_progress_view(
    shell: &FolioShell,
    agent: &AcpRegistryAgent,
) -> (SharedString, f32, bool) {
    let Some(prog) = shell.acp_install_progress.get(&agent.id) else {
        let label = shell.t(
            &LocalizedMessage::new(keys::AGENTS_INSTALL_IN_PROGRESS)
                .with_arg("name", agent.name.clone()),
        );
        return (label, 0.0, true);
    };
    match prog.stage {
        AcpInstallStage::Connecting => (
            shell.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_STAGE_CONNECTING)),
            0.0,
            true,
        ),
        AcpInstallStage::Downloading => {
            if let Some(total) = prog.total_bytes.filter(|t| *t > 0) {
                let pct = ((prog.downloaded_bytes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
                    as f32;
                let label = shell.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_STAGE_DOWNLOADING)
                        .with_arg("pct", (pct.round() as u32).to_string())
                        .with_arg("downloaded", format_acp_bytes(prog.downloaded_bytes))
                        .with_arg("total", format_acp_bytes(total)),
                );
                (label, pct, false)
            } else {
                let label = shell.t(
                    &LocalizedMessage::new(keys::AGENTS_INSTALL_STAGE_DOWNLOADING_UNKNOWN)
                        .with_arg("downloaded", format_acp_bytes(prog.downloaded_bytes)),
                );
                (label, 0.0, true)
            }
        }
        AcpInstallStage::Extracting => (
            shell.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_STAGE_EXTRACTING)),
            100.0,
            true,
        ),
        AcpInstallStage::Verifying => (
            shell.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_STAGE_VERIFYING)),
            100.0,
            false,
        ),
    }
}

pub(crate) fn render_acp_installing_progress(
    id: impl Into<ElementId>,
    pct: f32,
    indeterminate: bool,
    cx: &App,
) -> AnyElement {
    Progress::new(id)
        .xsmall()
        .loading(indeterminate)
        .value(pct)
        .color(cx.theme().primary)
        .into_any_element()
}

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_acp_agent_card(
        &self,
        idx: usize,
        agent: &AcpRegistryAgent,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let installed = self.agent_panel.installed_acp_ids.contains(&agent.id);
        let installed_ver = self.agent_panel.installed_acp_versions.get(&agent.id);
        let update_available =
            installed_ver.is_some_and(|v| !agent.version.is_empty() && v != &agent.version);
        let is_installing = self.installing_acp_ids.contains(&agent.id);
        let compat = agent.check_compatibility();
        let reaction = self.acp_recent_reactions.get(&agent.id);

        let (border_color, card_bg) = if is_installing {
            (
                cx.theme().primary.opacity(0.60),
                cx.theme().primary.opacity(0.05),
            )
        } else if let Some((ok, _, ts)) = reaction {
            let elapsed = ts.elapsed().as_secs_f32();
            let fade = (1.0 - (elapsed / 2.4)).clamp(0.15, 1.0);
            if *ok {
                (
                    cx.theme().success.opacity(0.8 * fade),
                    cx.theme().success.opacity(0.08 * fade),
                )
            } else {
                (
                    cx.theme().danger.opacity(0.85 * fade),
                    cx.theme().danger.opacity(0.08 * fade),
                )
            }
        } else {
            (cx.theme().border, cx.theme().secondary)
        };

        let mut title_row = div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .h_flex()
            .items_center()
            .gap_1p5()
            .child(crate::icons::acp_agent_icon_element(&agent.id, 16.0, cx))
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(agent.name.clone()),
            );

        if !agent.version.trim().is_empty() {
            let ver = if agent.version.starts_with('v') {
                agent.version.clone()
            } else {
                format!("v{}", agent.version)
            };
            title_row = title_row.child(
                div()
                    .flex_shrink_0()
                    .px_1p5()
                    .py_0p5()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().background)
                    .text_size(px(10.0))
                    .text_color(cx.theme().muted_foreground)
                    .child(ver),
            );
        }

        for ch in agent.distribution_channels() {
            title_row = title_row.child(
                div()
                    .flex_shrink_0()
                    .px_1p5()
                    .py_0p5()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().primary.opacity(0.12))
                    .text_size(px(10.0))
                    .text_color(cx.theme().primary)
                    .child(ch),
            );
        }

        if let Some(license) = agent.license.as_deref().filter(|l| !l.trim().is_empty()) {
            title_row = title_row.child(
                div()
                    .flex_shrink_0()
                    .px_1p5()
                    .py_0p5()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().background)
                    .text_size(px(10.0))
                    .text_color(cx.theme().muted_foreground)
                    .child(license.to_owned()),
            );
        }

        let support = agent.platform_support();
        let mut meta_row = div().h_flex().items_center().gap_2().flex_wrap();
        let mut os_icons = div().h_flex().items_center().gap_1();
        if support.linux {
            os_icons = os_icons.child(
                Icon::new(FolioIcon::Linux)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        if support.macos {
            os_icons = os_icons.child(
                Icon::new(FolioIcon::MacOs)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        if support.windows {
            os_icons = os_icons.child(
                Icon::new(FolioIcon::Windows)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        meta_row = meta_row.child(os_icons);

        let arch_label = match (support.x64, support.arm64, support.universal) {
            (_, _, true) => "Universal (x64 / arm64)",
            (true, true, false) => "x64 · arm64",
            (true, false, false) => "x64",
            (false, true, false) => "arm64",
            (false, false, false) => "Platform-specific",
        };
        meta_row = meta_row.child(
            div()
                .text_size(px(10.0))
                .text_color(cx.theme().muted_foreground)
                .child(arch_label),
        );

        if let Some(website) = agent.website.clone().filter(|u| !u.trim().is_empty()) {
            let web_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_WEBSITE_BTN));
            meta_row = meta_row.child(
                Button::new(ElementId::Name(format!("acp-web-{idx}").into()))
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::ExternalLink)
                    .label(web_lbl)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.open_url(&website);
                    })),
            );
        }
        if let Some(repo) = agent.repository.clone().filter(|u| !u.trim().is_empty()) {
            let repo_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_REPO_BTN));
            meta_row = meta_row.child(
                Button::new(ElementId::Name(format!("acp-repo-{idx}").into()))
                    .ghost()
                    .xsmall()
                    .icon(LucideIcon::GitBranch)
                    .label(repo_lbl)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.open_url(&repo);
                    })),
            );
        }
        if let Some(author) = agent.authors.first().filter(|s| !s.trim().is_empty()) {
            let author_lbl = self.t(
                &LocalizedMessage::new(keys::AGENTS_BY_AUTHOR)
                    .with_arg("author", author.trim().to_owned()),
            );
            meta_row = meta_row.child(
                div()
                    .text_size(px(10.0))
                    .text_color(cx.theme().muted_foreground)
                    .child(author_lbl),
            );
        }

        if let Some((ok, Some(note), _)) = reaction {
            let color = if *ok {
                cx.theme().success
            } else {
                cx.theme().danger
            };
            meta_row = meta_row.child(
                div()
                    .text_size(px(10.0))
                    .text_color(color)
                    .child(note.clone()),
            );
        } else if !installed {
            match &compat {
                AcpCompatibility::Supported => {}
                AcpCompatibility::UnsupportedPlatform { reason } => {
                    meta_row = meta_row.child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().warning.opacity(0.14))
                            .text_size(px(10.0))
                            .text_color(cx.theme().warning)
                            .child(reason.clone()),
                    );
                }
                AcpCompatibility::MissingTool { tool } => {
                    meta_row = meta_row.child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().warning.opacity(0.14))
                            .text_size(px(10.0))
                            .text_color(cx.theme().warning)
                            .child(format!("Requires `{tool}` on PATH")),
                    );
                }
            }
        }

        let agent_owned = agent.clone();
        let id_remove = agent.id.clone();
        let kind_open = ThreadKind::AcpAgent {
            id: agent.id.clone(),
            name: agent.name.clone(),
        };

        let (install_label, install_pct, install_indeterminate) = if is_installing {
            acp_install_progress_view(self, agent)
        } else {
            (SharedString::default(), 0.0, true)
        };

        let action_el = if is_installing {
            let cancel_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_CANCEL));
            let id_cancel = agent.id.clone();
            div()
                .h_flex()
                .items_center()
                .gap_1p5()
                .child(render_acp_installing_indicator(
                    ElementId::Name(format!("acp-card-circle-{idx}").into()),
                    ElementId::Name(format!("acp-card-marker-{idx}").into()),
                    install_label,
                    cx,
                ))
                .child(
                    Button::new(ElementId::Name(format!("acp-card-cancel-{idx}").into()))
                        .outline()
                        .xsmall()
                        .label(cancel_lbl)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.cancel_acp_install(&id_cancel, cx);
                        })),
                )
                .into_any_element()
        } else if installed {
            let badge_text = if update_available {
                self.t(
                    &LocalizedMessage::new(keys::AGENTS_UPDATE_AVAILABLE)
                        .with_arg("current", installed_ver.cloned().unwrap_or_default())
                        .with_arg("latest", agent.version.clone()),
                )
            } else {
                self.t(&LocalizedMessage::new(keys::AGENTS_INSTALLED_BADGE))
            };
            let update_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_UPDATE_BTN));
            let open_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_OPEN_BTN));

            div()
                .h_flex()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .rounded(cx.theme().radius)
                        .bg(if update_available {
                            cx.theme().warning.opacity(0.16)
                        } else {
                            cx.theme().success.opacity(0.14)
                        })
                        .text_size(px(10.0))
                        .text_color(if update_available {
                            cx.theme().warning
                        } else {
                            cx.theme().success
                        })
                        .child(badge_text),
                )
                .children(update_available.then(|| {
                    let agent_up = agent_owned.clone();
                    Button::new(ElementId::Name(format!("acp-update-{idx}").into()))
                        .primary()
                        .xsmall()
                        .label(update_lbl.clone())
                        .on_click(cx.listener(move |this, _, win, cx| {
                            this.request_install_acp_agent(agent_up.clone(), win, cx);
                        }))
                }))
                .child(
                    Button::new(ElementId::Name(format!("acp-open-{idx}").into()))
                        .primary()
                        .xsmall()
                        .label(open_lbl)
                        .on_click(cx.listener(move |this, _, win, cx| {
                            this.settings_open = false;
                            this.agent_panel.open = true;
                            this.start_new_agent_thread_kind(&kind_open, win, cx);
                        })),
                )
                .child({
                    let name_remove = agent.name.clone();
                    let remove_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_UNINSTALL_BTN));
                    Button::new(ElementId::Name(format!("acp-remove-{idx}").into()))
                        .outline()
                        .xsmall()
                        .label(remove_lbl)
                        .on_click(cx.listener(move |this, _, win, cx| {
                            this.request_uninstall_acp_agent(
                                id_remove.clone(),
                                name_remove.clone(),
                                win,
                                cx,
                            );
                        }))
                })
                .into_any_element()
        } else {
            match compat {
                AcpCompatibility::Supported => {
                    let install_lbl = self.t(&LocalizedMessage::new(keys::AGENTS_INSTALL_BTN));
                    Button::new(ElementId::Name(format!("acp-install-{idx}").into()))
                        .primary()
                        .xsmall()
                        .label(install_lbl)
                        .on_click(cx.listener(move |this, _, win, cx| {
                            this.request_install_acp_agent(agent_owned.clone(), win, cx);
                        }))
                        .into_any_element()
                }
                AcpCompatibility::UnsupportedPlatform { .. } => {
                    Button::new(ElementId::Name(format!("acp-incompatible-{idx}").into()))
                        .outline()
                        .xsmall()
                        .disabled(true)
                        .label("Incompatible")
                        .into_any_element()
                }
                AcpCompatibility::MissingTool { tool } => {
                    Button::new(ElementId::Name(format!("acp-missing-tool-{idx}").into()))
                        .outline()
                        .xsmall()
                        .disabled(true)
                        .label(format!("Needs {tool}"))
                        .into_any_element()
                }
            }
        };

        div()
            .id(ElementId::Name(format!("acp-reg-row-{idx}").into()))
            .w_full()
            .v_flex()
            .gap_2()
            .p_3()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(border_color)
            .bg(card_bg)
            .hover(|s| {
                s.bg(cx.theme().accent.opacity(0.32))
                    .border_color(cx.theme().primary.opacity(0.45))
            })
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap_1p5()
                            .child(title_row)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(agent.description.clone()),
                            )
                            .child(meta_row),
                    )
                    .child(action_el),
            )
            .when(is_installing, |d| {
                d.child(render_acp_installing_progress(
                    ElementId::Name(format!("acp-card-progress-{idx}").into()),
                    install_pct,
                    install_indeterminate,
                    cx,
                ))
            })
    }

}
