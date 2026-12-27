//! Presentation views for the Agent bounded context.

mod dialogs;
mod trust;

use crate::agent::AgentSettingsTab;
use crate::shell::FolioShell;
use crate::shell::settings::views::SettingsCategory;
use folio_agent::infrastructure::threads::ThreadKind;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

impl FolioShell {
    fn render_migration_menu_item(
        id: impl Into<SharedString>,
        icon: AnyElement,
        label: impl Into<SharedString>,
        badge: Option<&str>,
        kind: ThreadKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(ElementId::Name(id.into()))
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(cx.theme().radius)
            .text_xs()
            .text_color(cx.theme().popover_foreground)
            .cursor_pointer()
            .hover(|s| s.bg(cx.theme().secondary))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.start_agent_migration_with(&kind, window, cx);
            }))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(icon)
                    .child(label.into()),
            )
            .when_some(badge, |el, b| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().primary)
                        .child(b.to_owned()),
                )
            })
            .into_any_element()
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_migration_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut menu = div()
            .id("migration-agent-menu")
            .absolute()
            .top(px(34.0))
            .right(px(8.0))
            .w(px(288.0))
            .v_flex()
            .gap_0p5()
            .p_1p5()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .shadow_lg()
            .child(Self::render_migration_menu_item(
                "migration-opt-folio",
                Icon::new(LucideIcon::Sparkles).xsmall().into_any_element(),
                "Folio Agent",
                Some("Built-in"),
                ThreadKind::FolioAgent,
                cx,
            ))
            .child(Self::render_migration_menu_item(
                "migration-opt-terminal",
                Icon::new(LucideIcon::Terminal).xsmall().into_any_element(),
                "Terminal (CLI)",
                Some("Shell"),
                ThreadKind::Terminal,
                cx,
            ));

        let installed_acp: Vec<_> = self
            .agent_panel
            .acp_registry
            .iter()
            .filter(|a| self.agent_panel.installed_acp_ids.contains(&a.id))
            .collect();
        if !installed_acp.is_empty() {
            menu = menu
                .child(div().w_full().h(px(1.0)).my_1().bg(cx.theme().border))
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("ACP Agents"),
                );
            for (idx, agent) in installed_acp.iter().enumerate() {
                menu = menu.child(Self::render_migration_menu_item(
                    format!("migration-opt-acp-{idx}"),
                    crate::icons::acp_agent_icon_element(&agent.id, 14.0, cx),
                    agent.name.clone(),
                    Some("ACP"),
                    ThreadKind::AcpAgent {
                        id: agent.id.clone(),
                        name: agent.name.clone(),
                    },
                    cx,
                ));
            }
        }

        let installed_cli: Vec<_> = self
            .agent_panel
            .external_agents
            .iter()
            .filter(|a| a.installed)
            .collect();
        if !installed_cli.is_empty() {
            menu = menu
                .child(div().w_full().h(px(1.0)).my_1().bg(cx.theme().border))
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("CLI Agents"),
                );
            for (idx, cli) in installed_cli.iter().enumerate() {
                let has_acp = cli
                    .acp_agent_id
                    .as_ref()
                    .is_some_and(|id| self.agent_panel.installed_acp_ids.contains(id));
                let badge = match (has_acp, cli.version.as_deref()) {
                    (true, Some(ver)) => format!("ACP · {ver}"),
                    (true, None) => "ACP".to_owned(),
                    (false, Some(ver)) => format!("CLI · {ver}"),
                    (false, None) => "CLI".to_owned(),
                };
                let kind = if has_acp && let Some(acp_id) = &cli.acp_agent_id {
                    ThreadKind::AcpAgent {
                        id: acp_id.clone(),
                        name: cli.name.clone(),
                    }
                } else {
                    ThreadKind::ExternalAgent {
                        name: cli.name.clone(),
                        command: cli.command.clone(),
                    }
                };
                menu = menu.child(Self::render_migration_menu_item(
                    format!("migration-opt-cli-{idx}"),
                    Icon::new(LucideIcon::Terminal).xsmall().into_any_element(),
                    format!("{} ({})", cli.name, cli.command),
                    Some(badge.as_str()),
                    kind,
                    cx,
                ));
            }
        }

        if installed_acp.is_empty() && installed_cli.is_empty() {
            menu = menu
                .child(div().w_full().h(px(1.0)).my_1().bg(cx.theme().border))
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("No external CLI or ACP agents detected"),
                );
        }

        menu = menu
            .child(div().w_full().h(px(1.0)).my_1().bg(cx.theme().border))
            .child(
                div()
                    .id("migration-opt-configure-agents")
                    .w_full()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(cx.theme().radius)
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .cursor_pointer()
                    .hover(|s| s.bg(cx.theme().secondary).text_color(cx.theme().foreground))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.migration_menu_open = false;
                        this.settings_category = SettingsCategory::Agent;
                        this.agent_settings_tab = AgentSettingsTab::AcpRegistry;
                        this.settings_open = true;
                        cx.notify();
                    }))
                    .child(Icon::new(LucideIcon::Settings2).xsmall())
                    .child("Configure / Install ACP & CLI Agents…"),
            );

        menu.into_any_element()
    }

    pub(crate) fn render_migration_banner(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let banner_text = if self.migration_banner_visible {
            self.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_BANNER))
        } else {
            self.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_RECENT_READY))
        };
        div()
            .relative()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_1p5()
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(cx.theme().foreground)
                    .child(Icon::new(LucideIcon::Sparkles).xsmall())
                    .child(banner_text),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1p5()
                    .when(self.external_agent_snapshot.is_some(), |el| {
                        el.child(
                            Button::new("migration-banner-review")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::FileDiff).xsmall())
                                .label(self.t(&LocalizedMessage::new(
                                    keys::AGENT_MIGRATION_REVIEW_CHANGES,
                                )))
                                .on_click(cx.listener(|_, _, window, cx| {
                                    let shell_entity = cx.entity();
                                    dialogs::open_adaptation_review_dialog(shell_entity, window, cx);
                                })),
                        )
                        .child(
                            Button::new("migration-banner-revert")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::RotateCcw).xsmall())
                                .label(self.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_UNDO)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.revert_external_agent_snapshot(cx);
                                })),
                        )
                    })
                    .when(self.migration_banner_visible, |el| {
                        el.child(
                            Button::new("migration-banner-copy-prompt")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::Copy).xsmall())
                                .label("Copy Prompt")
                                .on_click(cx.listener(|_, _, window, cx| {
                                    let shell_entity = cx.entity();
                                    dialogs::open_migration_prompt_dialog(shell_entity, window, cx);
                                })),
                        )
                        .child(
                            Button::new("migration-banner-fix-agent")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::Wrench).xsmall())
                                .label("Fix with Agent")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.send_structure_repair_to_active_agent(window, cx);
                                })),
                        )
                        .child(
                            Button::new("migration-banner-cta")
                                .primary()
                                .xsmall()
                                .icon(IconName::ChevronDown)
                                .label(self.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_CTA)))
                                .on_click(cx.listener(Self::toggle_migration_menu)),
                        )
                    })
                    .child(
                        Button::new("migration-banner-dismiss")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.migration_banner_visible = false;
                                this.migration_menu_open = false;
                                if !this.migration_banner_visible {
                                    this.external_agent_snapshot = None;
                                }
                                cx.notify();
                            })),
                    ),
            )
    }
}

