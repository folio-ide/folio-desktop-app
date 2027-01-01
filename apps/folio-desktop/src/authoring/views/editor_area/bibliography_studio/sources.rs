use std::path::Path;

use crate::shell::FolioShell;
use folio_authoring::workspace::{
    BibSourceRow, collect_bib_source_rows_from_docs, create_empty_bib_file,
    delete_bib_entry_from_workspace, has_bib_backup, restore_bib_backup, sync_bib_backup,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{
    Anchor, ClipboardItem, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};

impl FolioShell {
    pub(super) fn render_bib_source_row(
        &self,
        ix: usize,
        row: &BibSourceRow,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let mut meta_parts = Vec::new();
        if !row.meta.author.is_empty() {
            meta_parts.push(row.meta.author.clone());
        }
        if !row.meta.venue.is_empty() {
            meta_parts.push(row.meta.venue.clone());
        }
        if !row.meta.year.is_empty() {
            meta_parts.push(row.meta.year.clone());
        }
        let meta_line = meta_parts.join(" · ");
        let key_tag = format!("@{}", row.entry.key);

        let usage_el = if row.cite_count == 0 {
            Tag::secondary()
                .small()
                .child(self.t(&LocalizedMessage::new(keys::BIB_STUDIO_UNCITED_BADGE)))
                .into_any_element()
        } else {
            let lbl = if row.cite_count == 1 {
                self.t(&LocalizedMessage::new(keys::BIB_STUDIO_CITE_ONE))
            } else {
                self.t(
                    &LocalizedMessage::new(keys::BIB_STUDIO_CITE_MANY)
                        .with_arg("count", row.cite_count as i64),
                )
            };
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(lbl)
                .into_any_element()
        };

        let copy_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_MENU_COPY_KEY));
        let insert_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_MENU_INSERT));
        let open_bib_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_MENU_OPEN_BIB));
        let delete_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_MENU_DELETE));

        let key_for_menu = row.entry.key.clone();
        let shell_ent = cx.entity();

        let container = h_flex()
            .id(("bib-row", ix))
            .w_full()
            .px(px(14.))
            .py(px(11.))
            .items_center()
            .justify_between()
            .gap(px(12.))
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .hover(|s| s.border_color(theme.primary.opacity(0.6)));

        container
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Icon::new(LucideIcon::FileText)
                            .size(px(16.))
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(row.meta.title.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(meta_line),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.primary)
                            .child(key_tag),
                    )
                    .child(div().w(px(64.)).flex().justify_end().child(usage_el))
                    .child(
                        Button::new(("bib-row-menu", ix))
                            .ghost()
                            .xsmall()
                            .icon(LucideIcon::Ellipsis)
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                let k1 = key_for_menu.clone();
                                let k2 = key_for_menu.clone();
                                let k3 = key_for_menu.clone();
                                let sh_insert = shell_ent.clone();
                                let sh_open = shell_ent.clone();
                                let sh_del = shell_ent.clone();
                                menu.item(
                                    PopupMenuItem::new(copy_lbl.clone())
                                        .icon(LucideIcon::Copy)
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                format!("@{k1}"),
                                            ));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(insert_lbl.clone())
                                        .icon(LucideIcon::Plus)
                                        .on_click(move |_, win, cx| {
                                            sh_insert.update(cx, |s, cx| {
                                                s.insert_citation_into_active_editor(&k2, win, cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(open_bib_lbl.clone())
                                        .icon(LucideIcon::BookOpen)
                                        .on_click(move |_, win, cx| {
                                            sh_open.update(cx, |s, cx| {
                                                s.open_workspace_rel_if_exists(
                                                    Path::new("references.bib"),
                                                    win,
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new(delete_lbl.clone())
                                        .icon(LucideIcon::Trash)
                                        .on_click(move |_, _, cx| {
                                            sh_del.update(cx, |s, cx| {
                                                s.delete_bib_source_by_key(&k3, cx);
                                            });
                                        }),
                                )
                            }),
                    ),
            )
    }

    pub(crate) fn sync_bib_backup(ws_root: &Path) {
        sync_bib_backup(ws_root);
    }

    pub(crate) fn has_bib_backup(ws_root: &Path) -> bool {
        has_bib_backup(ws_root)
    }

    pub(crate) fn restore_bib_from_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        if restore_bib_backup(&ws_root) {
            let msg = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_RESTORED));
            window.push_notification(
                gpui_kit::component::notification::Notification::success(msg),
                cx,
            );
            self.refresh_bibliography_async(cx);
            cx.notify();
        }
    }

    pub(crate) fn create_empty_bib_file(&mut self, cx: &mut Context<Self>) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let _ = create_empty_bib_file(&ws_root);
        self.refresh_bibliography_async(cx);
        cx.notify();
    }

    pub(crate) fn refresh_bibliography_async(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.as_ref() else {
            self.bibliography.rows.clear();
            self.bibliography.bib_exists = false;
            self.bibliography.bib_has_backup = false;
            return;
        };
        self.bibliography.refresh_gen = self.bibliography.refresh_gen.wrapping_add(1);
        let generation = self.bibliography.refresh_gen;
        let ws_root = ws.root().to_path_buf();
        let docs: Vec<(folio_kernel::DocumentFormat, std::path::PathBuf, Option<String>)> = ws
            .entries()
            .map(|doc| {
                let text = ws.buffer(doc.id()).map(|b| b.text().to_owned());
                (
                    doc.format().clone(),
                    ws_root.join(doc.relative_path()),
                    text,
                )
            })
            .collect();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bib_exists = ws_root.join("references.bib").exists();
                    let bib_has_backup = if bib_exists {
                        false
                    } else {
                        has_bib_backup(&ws_root)
                    };
                    let rows = collect_bib_source_rows_from_docs(&ws_root, &docs);
                    (rows, bib_exists, bib_has_backup)
                })
                .await;

            let _ = this.update(cx, |shell, cx| {
                if shell.bibliography.refresh_gen != generation {
                    return;
                }
                shell.bibliography.rows = result.0;
                shell.bibliography.bib_exists = result.1;
                shell.bibliography.bib_has_backup = result.2;
                shell.project_files.sidebar_counts.bib_entries = shell.bibliography.rows.len();
                cx.notify();
            });
        })
        .detach();
    }

    fn insert_citation_into_active_editor(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bibliography.open = false;
        let snippet = format!("[@{key}]");
        let focused = self.pane_tree.focused();
        if let Some(pid) = focused
            && let Some(pe) = self.pane_editors.get(&pid)
        {
            pe.editor.update(cx, |st, cx| {
                st.insert(&snippet, window, cx);
            });
        }
        cx.notify();
    }

    fn delete_bib_source_by_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        if delete_bib_entry_from_workspace(&ws_root, key) {
            self.refresh_bibliography_async(cx);
            cx.notify();
        }
    }
}
