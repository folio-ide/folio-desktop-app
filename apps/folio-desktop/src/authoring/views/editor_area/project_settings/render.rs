use super::ProjectOrderFileItem;
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};

#[derive(Clone)]
struct DraggedOrderFile {
    index: usize,
    file_name: String,
    display_title: String,
}

struct DraggedOrderFilePreview {
    file_name: String,
    display_title: String,
}

impl Render for DraggedOrderFilePreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().background)
            .shadow_md()
            .h_flex()
            .items_center()
            .gap_2()
            .child(
                Icon::new(LucideIcon::GripVertical)
                    .xsmall()
                    .text_color(cx.theme().primary),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground)
                    .child(self.file_name.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.display_title.clone()),
            )
    }
}

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(in crate::authoring::views) fn render_project_settings(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let metrics = crate::layout_metrics::LayoutMetrics::from_window(window);
        let breadcrumb = format!(
            "{} > {}",
            self.t(&LocalizedMessage::new(keys::IDE_NAV_PROJECT_SETTINGS)),
            self.t(&LocalizedMessage::new(keys::PROJ_FILES_HEADING))
        );
        let heading = self.t(&LocalizedMessage::new(keys::PROJ_FILES_HEADING));
        let subtitle = self.t(&LocalizedMessage::new(keys::PROJ_FILES_SUBTITLE));
        let add_lbl = self.t(&LocalizedMessage::new(keys::PROJ_FILES_ADD_FILE));

        let pending_banner = self.project_files.dirty.then(|| {
            let note = self
                .project_files.pending_note
                .clone()
                .unwrap_or_else(|| {
                    self.t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_TITLE))
                        .to_string()
                });
            let pending_sub = self.t(&LocalizedMessage::new(keys::PROJ_FILES_PENDING_SUBTITLE));
            let apply_lbl = self.t(&LocalizedMessage::new(keys::PROJ_FILES_APPLY_ORDER));
            let cancel_lbl = self.t(&LocalizedMessage::new(keys::PROJ_FILES_CANCEL));
            div()
                .w_full()
                .p_4()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().muted.opacity(0.6))
                .h_flex()
                .items_start()
                .gap_3()
                .child(
                    div().pt_0p5().child(
                        Icon::new(LucideIcon::Info)
                            .small()
                            .text_color(cx.theme().primary),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .v_flex()
                        .gap_3()
                        .child(
                            div()
                                .v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(note),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(pending_sub),
                                ),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("project-files-apply-btn")
                                        .primary()
                                        .small()
                                        .label(apply_lbl)
                                        .on_click(cx.listener(|this, _, win, cx| {
                                            this.apply_project_file_order(win, cx);
                                        })),
                                )
                                .child(
                                    Button::new("project-files-cancel-btn")
                                        .ghost()
                                        .small()
                                        .label(cancel_lbl)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.reload_project_order_items();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
        });

        let mut groups: Vec<(String, Vec<(usize, &ProjectOrderFileItem)>)> = Vec::new();
        for (idx, item) in self.project_files.items.iter().enumerate() {
            if let Some((_, list)) = groups.iter_mut().find(|(f, _)| f == &item.folder) {
                list.push((idx, item));
            } else {
                groups.push((item.folder.clone(), vec![(idx, item)]));
            }
        }

        let mut active_pos = 0_usize;

        let mut sections_col = div().w_full().v_flex().gap_4();
        for (folder, rows) in groups {
            let section_title = self.t(&LocalizedMessage::new(folder_section_label_key(&folder)));
            let count_lbl = self.t(
                &LocalizedMessage::new(keys::PROJ_FILES_COUNT)
                    .with_arg("count", i64::try_from(rows.len()).unwrap_or(i64::MAX)),
            );

            let mut card = div()
                .w_full()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().muted.opacity(0.35))
                .p_3()
                .v_flex()
                .gap_2()
                .child(
                    div()
                        .w_full()
                        .px_1()
                        .pb_1()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(cx.theme().foreground)
                                        .child(section_title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(folder),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(count_lbl),
                        ),
                );

            for (idx, item) in rows {
                if item.included {
                    active_pos += 1;
                }
                let pos_lbl = if item.included {
                    self.t(
                        &LocalizedMessage::new(keys::PROJ_FILES_POS)
                            .with_arg("pos", i64::try_from(active_pos).unwrap_or(i64::MAX)),
                    )
                } else {
                    SharedString::from("—")
                };
                let is_highlighted =
                    self.project_files.highlight.as_deref() == Some(item.rel_path.as_str());
                let drag_payload = DraggedOrderFile {
                    index: idx,
                    file_name: item.file_name.clone(),
                    display_title: item.display_title.clone(),
                };

                let mut row_div = div()
                    .id(("project-order-row", idx))
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(if is_highlighted {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .bg(if is_highlighted {
                        cx.theme().primary.opacity(0.08)
                    } else {
                        cx.theme().background
                    })
                    .h_flex()
                    .items_center()
                    .gap_3()
                    .cursor_grab()
                    .on_drag(drag_payload, |dragged, _, _, cx| {
                        let file_name = dragged.file_name.clone();
                        let display_title = dragged.display_title.clone();
                        cx.new(|_| DraggedOrderFilePreview {
                            file_name,
                            display_title,
                        })
                    })
                    .drag_over::<DraggedOrderFile>(|style, _, _, cx| {
                        style
                            .border_color(cx.theme().primary)
                            .bg(cx.theme().primary.opacity(0.06))
                    })
                    .on_drop(cx.listener(move |this, dragged: &DraggedOrderFile, _, cx| {
                        this.move_project_order_item(dragged.index, idx, cx);
                    }))
                    .child(
                        Icon::new(LucideIcon::GripVertical)
                            .xsmall()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .w(px(210.0))
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(cx.theme().foreground)
                            .truncate()
                            .child(item.file_name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(item.display_title.clone()),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .text_right()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(pos_lbl),
                    )
                    .child(
                        Switch::new(("project-order-include", idx))
                            .checked(item.included)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.toggle_project_order_item(idx, *checked, cx);
                            })),
                    );

                if !item.included {
                    row_div = row_div.opacity(0.55);
                }

                card = card.child(row_div);
            }

            sections_col = sections_col.child(card);
        }

        let manual_order_card = (!self.project_files.dirty
            && is_manual_order(&self.project_files.items))
        .then(|| {
            let order_title = self.t(&LocalizedMessage::new(keys::PROJ_FILES_MANUAL_ORDER_TITLE));
            let order_desc = self.t(&LocalizedMessage::new(keys::PROJ_FILES_MANUAL_ORDER_DESC));
            let reset_lbl = self.t(&LocalizedMessage::new(keys::PROJ_FILES_RESET_ALPHA));
            div()
                .w_full()
                .p_4()
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().muted.opacity(0.45))
                .h_flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(order_title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(order_desc),
                        ),
                )
                .child(
                    Button::new("project-files-reset-alpha-btn")
                        .outline()
                        .small()
                        .label(reset_lbl)
                        .on_click(cx.listener(|this, _, win, cx| {
                            this.reset_project_order_to_name(win, cx);
                        })),
                )
        });

        div()
            .id("project-settings-files-scroll")
            .size_full()
            .overflow_y_scrollbar()
            .bg(cx.theme().background)
            .p_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(metrics.page_content_max_width()))
                    .mx_auto()
                    .v_flex()
                    .gap_5()
                    .child(
                        div()
                            .w_full()
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(breadcrumb),
                                    )
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(heading),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                Button::new("project-files-add-btn")
                                    .outline()
                                    .small()
                                    .icon(LucideIcon::Plus)
                                    .label(add_lbl)
                                    .on_click(cx.listener(|_, _, win, cx| {
                                        Self::prompt_add_order_file(win, cx);
                                    })),
                            ),
                    )
                    .children(pending_banner)
                    .child(sections_col)
                    .children(manual_order_card),
            )
            .into_any_element()
    }
}

fn folder_section_label_key(folder: &str) -> folio_settings::i18n::MessageKey {
    match folder {
        "front-matter" => keys::PROJ_FILES_SECTION_FRONT_MATTER,
        "chapters" => keys::PROJ_FILES_SECTION_CHAPTERS,
        "content" => keys::PROJ_FILES_SECTION_CONTENT,
        "markdown" => keys::PROJ_FILES_SECTION_MARKDOWN,
        "typst" => keys::PROJ_FILES_SECTION_TYPST,
        "back-matter" => keys::PROJ_FILES_SECTION_BACK_MATTER,
        "annexes" => keys::PROJ_FILES_SECTION_ANNEXES,
        _ => keys::PROJ_FILES_SECTION_DOCUMENTS,
    }
}

fn is_manual_order(items: &[ProjectOrderFileItem]) -> bool {
    items.windows(2).any(|w| {
        w[0].folder == w[1].folder && w[0].file_name > w[1].file_name
    })
}
