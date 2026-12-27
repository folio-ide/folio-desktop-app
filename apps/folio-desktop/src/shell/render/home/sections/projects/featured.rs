use super::super::super::super::*;
use crate::shell::HomeSection;
use crate::shell::render::home::snapshots;
use folio_settings::i18n::MessageKey;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tag::Tag;

impl FolioShell {
    pub(super) fn render_continue_where_left_off_card(
        &self,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let snap = self.project_snapshots.get(path);
        let folder_name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let title = snap
            .and_then(|s| s.title.as_deref())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(&folder_name)
            .to_owned();
        let subtitle = snap
            .and_then(|s| s.last_file.as_deref())
            .map_or_else(|| path.display().to_string(), str::to_owned);
        let pages_label = snap.and_then(|s| s.page_count).map(|n| {
            self.t(
                &LocalizedMessage::new(keys::HOME_PROJECTS_PAGES_PILL)
                    .with_plural_count(i64::try_from(n).unwrap_or(i64::MAX))
                    .with_arg("count", n.to_string()),
            )
        });
        let diag_count = snap.map_or(0, |s| s.diagnostics_count);
        let diag_label = self.t(
            &LocalizedMessage::new(keys::HOME_PROJECTS_ISSUES_PILL)
                .with_plural_count(i64::try_from(diag_count).unwrap_or(i64::MAX))
                .with_arg("count", diag_count.to_string()),
        );
        let pills = render_snapshot_pills(snap, pages_label, diag_label);
        let thumb_el = self.render_project_thumb_box(path, cx);
        let path_open = path.to_path_buf();

        div()
            .w_full()
            .p_4()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .h_flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap_4()
                    .when_some(thumb_el, gpui_kit::gpui::ParentElement::child)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_CONTINUE))),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(subtitle),
                            )
                            .child(pills),
                    ),
            )
            .child(
                Button::new("home-featured-open")
                    .outline()
                    .small()
                    .label(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_OPEN)))
                    .on_click(cx.listener(move |this, _, win, cx| {
                        this.select_home_project(Some(path_open.clone()), cx);
                        this.open_home_project_in_editor(win, cx);
                    })),
            )
    }

    pub(super) fn render_projects_empty_guide(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<(&'static str, LucideIcon, MessageKey, MessageKey)> = vec![
            (
                "projects-empty-ask",
                LucideIcon::Sparkles,
                keys::HOME_PROJECTS_EMPTY_ASK_TITLE,
                keys::HOME_PROJECTS_EMPTY_ASK_DESC,
            ),
            (
                "projects-empty-create",
                LucideIcon::FilePlus,
                keys::HOME_PROJECTS_EMPTY_CREATE_TITLE,
                keys::HOME_PROJECTS_EMPTY_CREATE_DESC,
            ),
            (
                "projects-empty-open",
                LucideIcon::FolderOpen,
                keys::HOME_PROJECTS_EMPTY_OPEN_TITLE,
                keys::HOME_PROJECTS_EMPTY_OPEN_DESC,
            ),
            (
                "projects-empty-adapt",
                LucideIcon::FolderSync,
                keys::HOME_PROJECTS_EMPTY_ADAPT_TITLE,
                keys::HOME_PROJECTS_EMPTY_ADAPT_DESC,
            ),
        ];

        div()
            .w_full()
            .v_flex()
            .gap_3()
            .pt_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_EMPTY_LEAD))),
            )
            .child(
                div()
                    .w_full()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary.opacity(0.4))
                    .overflow_hidden()
                    .v_flex()
                    .children(rows.into_iter().enumerate().map(
                        |(ix, (id, icon, title_key, desc_key))| {
                            ListItem::new(id)
                                .py_3()
                                .px_4()
                                .when(ix < 3, |el| el.border_b_1().border_color(cx.theme().border))
                                .on_click(cx.listener(move |this, ev, win, cx| {
                                    match ix {
                                        0 => {
                                            this.home_section = HomeSection::Compose;
                                            cx.notify();
                                        }
                                        1 => this.open_new_project_modal(ev, win, cx),
                                        2 => this.prompt_open_folder(ev, win, cx),
                                        _ => this.open_convert_folder_view(cx),
                                    }
                                }))
                                .child(
                                    div()
                                        .w_full()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    Icon::new(icon)
                                                        .small()
                                                        .text_color(cx.theme().muted_foreground),
                                                )
                                                .child(
                                                    div()
                                                        .v_flex()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(cx.theme().foreground)
                                                                .child(self.t(&LocalizedMessage::new(
                                                                    title_key,
                                                                ))),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(self.t(&LocalizedMessage::new(
                                                                    desc_key,
                                                                ))),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            Icon::new(IconName::ChevronRight)
                                                .xsmall()
                                                .text_color(cx.theme().muted_foreground),
                                        ),
                                )
                        },
                    )),
            )
    }
}

fn render_snapshot_pills(
    snap: Option<&snapshots::ProjectSnapshot>,
    pages_label: Option<SharedString>,
    diag_label: SharedString,
) -> impl IntoElement + use<> {
    let preset_lang = match (
        snap.and_then(|s| s.preset.as_deref()),
        snap.and_then(|s| s.language.as_deref()),
    ) {
        (Some(p), Some(l)) => Some(format!("{p}, {l}")),
        (Some(p), None) => Some(p.to_owned()),
        (None, Some(l)) => Some(l.to_owned()),
        (None, None) => None,
    };
    let diag_count = snap.map_or(0, |s| s.diagnostics_count);

    div()
        .pt_1()
        .h_flex()
        .items_center()
        .gap_1p5()
        .when_some(preset_lang, |el, label| {
            el.child(Tag::secondary().xsmall().child(label))
        })
        .when_some(pages_label, |el, label| {
            el.child(Tag::secondary().xsmall().child(label))
        })
        .child(if diag_count > 0 {
            Tag::warning().xsmall().child(diag_label)
        } else {
            Tag::secondary().xsmall().child(diag_label)
        })
}
