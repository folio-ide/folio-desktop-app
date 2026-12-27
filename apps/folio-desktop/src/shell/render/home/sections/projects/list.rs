use super::super::super::super::*;
use crate::shell::HomeSection;
use crate::shell::render::home::snapshots;
use folio_authoring::workspace::reveal_path_in_os;
use folio_settings::i18n::MessageKey;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Icon;
use gpui_kit::component::input::Input;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::gpui::Anchor;

impl FolioShell {
    pub(super) fn render_projects_table(
        &self,
        recents: &[PathBuf],
        empty: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let query = self.home_projects_filter.trim().to_lowercase();
        let filtered_recents: Vec<PathBuf> = recents
            .iter()
            .filter(|p| {
                if query.is_empty() {
                    return true;
                }
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let title = self
                    .project_snapshots
                    .get(p)
                    .and_then(|s| s.title.as_deref())
                    .map(str::to_lowercase)
                    .unwrap_or_default();
                name.contains(&query)
                    || title.contains(&query)
                    || p.to_string_lossy().to_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        let table_header = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .pt_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_ALL_TITLE))),
            )
            .child(
                div().w(px(220.0)).child(
                    Input::new(&self.home_projects_filter_input)
                        .small()
                        .prefix(Icon::new(LucideIcon::Search).xsmall()),
                ),
            );

        let columns_bar = div()
            .w_full()
            .px_3()
            .py_1p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .h_flex()
            .items_center()
            .gap_3()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_COL_NAME))),
            )
            .child(
                div()
                    .w(px(130.0))
                    .flex_shrink_0()
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_COL_FORMAT))),
            )
            .child(
                div()
                    .w(px(64.0))
                    .flex_shrink_0()
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_COL_PAGES))),
            )
            .child(
                div()
                    .w(px(90.0))
                    .flex_shrink_0()
                    .child(self.t(&LocalizedMessage::new(keys::HOME_PROJECTS_COL_MODIFIED))),
            )
            .child(div().w(px(32.0)).flex_shrink_0());

        let empty_msg = if query.is_empty() {
            empty.to_owned()
        } else {
            self.t(
                &LocalizedMessage::new(keys::HOME_PROJECTS_SEARCH_NO_RESULTS)
                    .with_arg("query", self.home_projects_filter.trim().to_owned()),
            )
            .to_string()
        };
        let rows_box = div()
            .w_full()
            .v_flex()
            .child(columns_bar)
            .when(filtered_recents.is_empty(), |el| {
                el.child(
                    div()
                        .p_6()
                        .v_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_center()
                                .text_color(cx.theme().muted_foreground)
                                .child(empty_msg),
                        )
                        .when(!query.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("projects-search-clear")
                                            .outline()
                                            .small()
                                            .label(self.t(&LocalizedMessage::new(
                                                keys::HOME_PROJECTS_SEARCH_CLEAR,
                                            )))
                                            .on_click(cx.listener(|this, _, win, cx| {
                                                this.home_projects_filter.clear();
                                                this.home_projects_filter_input.update(
                                                    cx,
                                                    |state, cx| {
                                                        state.set_value("", win, cx);
                                                    },
                                                );
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("projects-search-open-folder")
                                            .primary()
                                            .small()
                                            .icon(IconName::FolderOpen)
                                            .label(self.t(&LocalizedMessage::new(
                                                keys::HOME_QUICK_OPEN_FOLDER,
                                            )))
                                            .on_click(cx.listener(Self::prompt_open_folder)),
                                    ),
                            )
                        }),
                )
            })
            .children(filtered_recents.into_iter().enumerate().map(|(ix, path)| {
                self.render_home_project_table_row(ix, &path, cx)
            }));

        div().w_full().v_flex().gap_2().child(table_header).child(rows_box)
    }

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

    fn render_home_project_table_row(
        &self,
        ix: usize,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let exists = path.exists();
        let (title, format_label, pages_label, modified_label) =
            format_project_row_meta(path, self.project_snapshots.get(path));
        let is_compliant = exists
            && folio_agent::application::migration::inspect_workspace_structure(path)
                .is_folio_compliant;
        let display_path = path.display().to_string();
        let is_selected = self.home_selected_project.as_deref() == Some(path);
        let path_open = path.to_path_buf();
        let path_new = path.to_path_buf();
        let path_locate = path.to_path_buf();
        let path_remove = path.to_path_buf();
        let path_remove_missing = path.to_path_buf();

        ListItem::new(("home-project-row", ix))
            .py_2p5()
            .px_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .selected(is_selected)
            .on_click(cx.listener(move |this, _, win, cx| {
                if path_open.exists() {
                    this.select_home_project(Some(path_open.clone()), cx);
                    this.home_section = HomeSection::Compose;
                    cx.notify();
                } else {
                    this.open_missing_project_dialog(path_open.clone(), win, cx);
                }
            }))
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                Icon::new(LucideIcon::FileText)
                                    .small()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .v_flex()
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(cx.theme().foreground)
                                                    .child(title),
                                            )
                                            .child(if !exists {
                                                Tag::danger().xsmall().outline().child(
                                                    self.t(&LocalizedMessage::new(
                                                        keys::HOME_PROJECTS_ROW_NOT_FOUND,
                                                    )),
                                                )
                                            } else if is_compliant {
                                                Tag::success().xsmall().outline().child(
                                                    self.t(&LocalizedMessage::new(
                                                        keys::HOME_PROJECTS_STATUS_COMPLIANT,
                                                    )),
                                                )
                                            } else {
                                                Tag::warning().xsmall().outline().child(
                                                    self.t(&LocalizedMessage::new(
                                                        keys::HOME_PROJECTS_STATUS_NEEDS_ADAPTATION,
                                                    )),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(display_path),
                                    ),
                            ),
                    )
                    .when(exists, |el| {
                        el.child(
                            div()
                                .w(px(130.0))
                                .flex_shrink_0()
                                .truncate()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format_label),
                        )
                        .child(
                            div()
                                .w(px(64.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(pages_label),
                        )
                        .child(
                            div()
                                .w(px(90.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(modified_label),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .child({
                                    let shell_entity = cx.entity();
                                    let open_lbl = self
                                        .t(&LocalizedMessage::new(keys::HOME_PROJECTS_MENU_OPEN));
                                    let reveal_lbl = self
                                        .t(&LocalizedMessage::new(keys::HOME_PROJECTS_MENU_REVEAL));
                                    let remove_lbl = self.t(&LocalizedMessage::new(
                                        keys::HOME_PROJECTS_ROW_REMOVE_RECENT,
                                    ));
                                    let p_open = path_new.clone();
                                    let p_reveal = path_new.clone();
                                    let p_remove = path_remove.clone();

                                    Button::new(("home-proj-row-menu", ix))
                                        .ghost()
                                        .xsmall()
                                        .icon(LucideIcon::Ellipsis)
                                        .dropdown_menu_with_anchor(
                                            Anchor::TopRight,
                                            move |menu, _, _| {
                                                let sh1 = shell_entity.clone();
                                                let sh2 = shell_entity.clone();
                                                let p1 = p_open.clone();
                                                let p2 = p_reveal.clone();
                                                let p3 = p_remove.clone();
                                                menu.item(
                                                    PopupMenuItem::new(open_lbl.clone())
                                                        .icon(IconName::FolderOpen)
                                                        .on_click(move |_, win, cx| {
                                                            sh1.update(cx, |s, cx| {
                                                                s.select_home_project(
                                                                    Some(p1.clone()),
                                                                    cx,
                                                                );
                                                                s.open_home_project_in_editor(
                                                                    win, cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new(reveal_lbl.clone())
                                                        .icon(LucideIcon::FolderSearch)
                                                        .on_click(move |_, _, _| {
                                                            reveal_path_in_os(&p2);
                                                        }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new(remove_lbl.clone())
                                                        .icon(IconName::Close)
                                                        .on_click(move |_, win, cx| {
                                                            sh2.update(cx, |s, cx| {
                                                                s.remove_recent_project(
                                                                    &p3, win, cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                            },
                                        )
                                }),
                        )
                    })
                    .when(!exists, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new(("home-proj-row-locate", ix))
                                        .outline()
                                        .xsmall()
                                        .label(self.t(&LocalizedMessage::new(
                                            keys::HOME_PROJECTS_ROW_LOCATE,
                                        )))
                                        .on_click(cx.listener(move |this, _, win, cx| {
                                            cx.stop_propagation();
                                            this.relocate_missing_project(
                                                path_locate.clone(),
                                                win,
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new(("home-proj-row-remove-missing", ix))
                                        .ghost()
                                        .xsmall()
                                        .label(self.t(&LocalizedMessage::new(
                                            keys::HOME_PROJECTS_ROW_REMOVE_RECENT,
                                        )))
                                        .on_click(cx.listener(move |this, _, win, cx| {
                                            cx.stop_propagation();
                                            this.remove_recent_project(
                                                &path_remove_missing,
                                                win,
                                                cx,
                                            );
                                        })),
                                ),
                        )
                    }),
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

fn format_project_row_meta(
    path: &std::path::Path,
    snap: Option<&snapshots::ProjectSnapshot>,
) -> (String, String, String, String) {
    let folder_name = path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let title = snap
        .and_then(|s| s.title.as_deref())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    let format_label = match (
        snap.and_then(|s| s.preset.as_deref()),
        snap.and_then(|s| s.language.as_deref()),
    ) {
        (Some(p), Some(l)) => format!("{p}, {l}"),
        (Some(p), None) => p.to_owned(),
        (None, Some(l)) => l.to_owned(),
        (None, None) => "—".to_owned(),
    };
    let pages_label = snap
        .and_then(|s| s.page_count)
        .map_or_else(|| "—".to_owned(), |n| n.to_string());
    let modified_label = snap
        .map(|s| s.updated_epoch_secs)
        .filter(|t| *t > 0)
        .map_or_else(
            || "—".to_owned(),
            folio_agent::infrastructure::threads::format_relative_age,
        );
    (title, format_label, pages_label, modified_label)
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
