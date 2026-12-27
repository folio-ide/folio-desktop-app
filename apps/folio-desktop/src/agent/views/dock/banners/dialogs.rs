use crate::shell::FolioShell;
use folio_agent::application::guardrails::{PromptLocale, build_structure_repair_prompt_for_locale};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _};
use gpui_kit::gpui::{ClipboardItem, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_kit::prelude::FluentBuilder as _;

pub(super) fn open_adaptation_review_dialog(
    shell_for_dialog: Entity<FolioShell>,
    window: &mut gpui_kit::gpui::Window,
    cx: &mut gpui_kit::App,
) {
    window.open_dialog(cx, move |dialog, _, cx| {
        let shell = shell_for_dialog.clone();
        let (diff, title, empty_msg, moved_lbl, created_lbl, modified_lbl, deleted_lbl, undo_all_lbl, close_lbl) = {
            let s = shell.read(cx);
            let diff = s
                .external_agent_snapshot
                .as_ref()
                .map(folio_agent::application::guardrails::WorkspaceGuardSnapshot::diff_current)
                .unwrap_or_default();
            (
                diff,
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_TITLE)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_EMPTY)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_MOVED)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_CREATED)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_MODIFIED)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_DELETED)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_UNDO_ALL)),
                s.t(&LocalizedMessage::new(keys::AGENT_MIGRATION_REVIEW_CLOSE)),
            )
        };

        let body = if diff.is_empty() {
            div()
                .py_3()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(empty_msg)
                .into_any_element()
        } else {
            div()
                .id("adaptation-diff-scroll")
                .max_h(px(340.0))
                .overflow_y_scrollbar()
                .v_flex()
                .gap_3()
                .when(!diff.moved_or_renamed.is_empty(), |el| {
                    el.child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(Tag::info().small().outline().child(moved_lbl))
                            .children(diff.moved_or_renamed.iter().map(|(from, to)| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("• {}  ->  {}", from.display(), to.display()))
                            })),
                    )
                })
                .when(!diff.created.is_empty(), |el| {
                    el.child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(Tag::success().small().outline().child(created_lbl))
                            .children(diff.created.iter().map(|p| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("+ {}", p.display()))
                            })),
                    )
                })
                .when(!diff.modified.is_empty(), |el| {
                    el.child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(Tag::warning().small().outline().child(modified_lbl))
                            .children(diff.modified.iter().map(|p| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("~ {}", p.display()))
                            })),
                    )
                })
                .when(!diff.deleted.is_empty(), |el| {
                    el.child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(Tag::danger().small().outline().child(deleted_lbl))
                            .children(diff.deleted.iter().map(|p| {
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("- {}", p.display()))
                            })),
                    )
                })
                .into_any_element()
        };

        let shell_revert = shell_for_dialog.clone();
        dialog
            .title(title)
            .w(px(560.0))
            .child(body)
            .footer(
                div()
                    .w_full()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("adaptation-review-revert")
                            .outline()
                            .small()
                            .icon(Icon::new(LucideIcon::RotateCcw).xsmall())
                            .label(undo_all_lbl)
                            .on_click(move |_, window, cx| {
                                shell_revert.update(cx, |s, cx| {
                                    s.revert_external_agent_snapshot(cx);
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("adaptation-review-close")
                            .primary()
                            .small()
                            .label(close_lbl)
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}

fn migration_locale_btn(
    id: &'static str,
    label: &'static str,
    target: PromptLocale,
    active: PromptLocale,
    shell_entity: Entity<FolioShell>,
) -> impl IntoElement {
    let btn = Button::new(id).xsmall().label(label);
    let btn = if active == target {
        btn.primary()
    } else {
        btn.outline()
    };
    btn.on_click(move |_, window, cx| {
        shell_entity.update(cx, |shell, cx| {
            shell.adapt_prompt_locale = target;
            cx.notify();
        });
        window.refresh();
    })
}

#[expect(clippy::too_many_lines)]
pub(super) fn open_migration_prompt_dialog(
    shell_for_dialog: Entity<FolioShell>,
    window: &mut gpui_kit::gpui::Window,
    cx: &mut gpui_kit::App,
) {
    window.open_dialog(cx, move |dialog, _, cx| {
        let shell = shell_for_dialog.clone();
        let this = shell.read(cx);
        let locale = this.adapt_prompt_locale;
        let ws_root = this
            .workspace
            .as_ref()
            .map_or_else(std::path::PathBuf::new, |w| w.root().to_path_buf());
        let prompt_text = build_structure_repair_prompt_for_locale(&ws_root, locale);
        let prompt_copy = prompt_text.clone();
        let prompt_send = prompt_text.clone();
        let shell_send = shell.clone();
        let english_btn = migration_locale_btn(
            "migration-dialog-en",
            "EN",
            PromptLocale::En,
            locale,
            shell.clone(),
        );
        let spanish_btn = migration_locale_btn(
            "migration-dialog-es",
            "ES",
            PromptLocale::Es,
            locale,
            shell,
        );
        let title = match locale {
            PromptLocale::En => "Migrate Project to Folio Architecture",
            PromptLocale::Es => "Migrar proyecto a la arquitectura de Folio",
        };
        let hint = match locale {
            PromptLocale::En => {
                "Copy this prompt into any external agent, or send it directly:"
            }
            PromptLocale::Es => {
                "Copia este prompt para pegarlo en cualquier agente, o envíalo directo:"
            }
        };
        let copy_label = match locale {
            PromptLocale::En => "Copy",
            PromptLocale::Es => "Copiar",
        };
        let send_label = match locale {
            PromptLocale::En => "Send to Agent",
            PromptLocale::Es => "Enviar al Agente",
        };

        dialog
            .w(px(560.0))
            .title(title)
            .child(
                div()
                    .v_flex()
                    .gap_2p5()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(hint),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(english_btn)
                                    .child(spanish_btn),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_h(px(280.0))
                            .overflow_y_scrollbar()
                            .p_3()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().background)
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .child(prompt_text),
                    ),
            )
            .footer(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("migration-dialog-copy")
                            .outline()
                            .small()
                            .icon(Icon::new(LucideIcon::Copy).xsmall())
                            .label(copy_label)
                            .on_click(move |_, window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    prompt_copy.clone(),
                                ));
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("migration-dialog-send")
                            .primary()
                            .small()
                            .icon(Icon::new(LucideIcon::Wrench).xsmall())
                            .label(send_label)
                            .on_click(move |_, window, cx| {
                                let prompt = prompt_send.clone();
                                shell_send.update(cx, |shell, cx| {
                                    shell.dispatch_prompt_to_active_agent(
                                        prompt,
                                        Some("folio-project-migration".to_owned()),
                                        window,
                                        cx,
                                    );
                                });
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}
