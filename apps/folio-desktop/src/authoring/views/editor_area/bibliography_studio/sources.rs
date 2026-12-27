use std::collections::HashMap;
use std::path::Path;

use crate::shell::FolioShell;
use folio_kernel::{
    BibEntry, BibEntryMetadata, extract_bib_metadata, extract_citation_hits, parse_bibtex_entries,
    remove_bibtex_entry,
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

#[derive(Debug, Clone)]
pub(super) struct BibSourceRow {
    pub entry: BibEntry,
    pub meta: BibEntryMetadata,
    pub cite_count: usize,
}

impl FolioShell {
    pub(super) fn render_bib_source_row(
        &self,
        ix: usize,
        row: &BibSourceRow,
        with_top_border: bool,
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

        let mut container = h_flex()
            .w_full()
            .px(px(14.))
            .py(px(11.))
            .items_center()
            .justify_between()
            .gap(px(12.))
            .hover(|s| s.bg(theme.list_hover));

        if with_top_border {
            container = container.border_t_1().border_color(theme.border);
        }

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
        let bib_path = ws_root.join("references.bib");
        if let Ok(content) = std::fs::read_to_string(&bib_path)
            && !content.trim().is_empty()
        {
            let folio_dir = ws_root.join(".folio");
            let _ = std::fs::create_dir_all(&folio_dir);
            let _ = std::fs::write(folio_dir.join("references.bib.bak"), content);
        }
    }

    pub(crate) fn has_bib_backup(ws_root: &Path) -> bool {
        ws_root.join(".folio/references.bib.bak").is_file()
    }

    pub(crate) fn restore_bib_from_backup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let bak_path = ws_root.join(".folio/references.bib.bak");
        if let Ok(content) = std::fs::read_to_string(&bak_path)
            && std::fs::write(ws_root.join("references.bib"), content).is_ok()
        {
            let msg = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_RESTORED));
            window.push_notification(
                gpui_kit::component::notification::Notification::success(msg),
                cx,
            );
            cx.notify();
        }
    }

    pub(crate) fn create_empty_bib_file(&mut self, cx: &mut Context<Self>) {
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let _ = std::fs::write(ws_root.join("references.bib"), "");
        cx.notify();
    }

    pub(super) fn collect_bib_source_rows(&self) -> Vec<BibSourceRow> {
        let Some(ws) = self.workspace.as_ref() else {
            return Vec::new();
        };
        Self::sync_bib_backup(ws.root());
        let bib_raw = std::fs::read_to_string(ws.root().join("references.bib")).unwrap_or_default();
        let entries = parse_bibtex_entries(&bib_raw);
        let mut counts: HashMap<String, usize> = HashMap::new();

        for doc in ws.entries() {
            let is_md = doc.format() == &folio_kernel::DocumentFormat::MARKDOWN;
            let text = ws
                .buffer(doc.id())
                .map(|b| b.text().to_owned())
                .or_else(|| std::fs::read_to_string(ws.root().join(doc.relative_path())).ok())
                .unwrap_or_default();
            for hit in extract_citation_hits(&text, is_md) {
                *counts.entry(hit.key).or_insert(0) += 1;
            }
        }

        let mut rows: Vec<BibSourceRow> = entries
            .into_iter()
            .map(|entry| {
                let meta = extract_bib_metadata(&entry);
                let cite_count = counts.get(&entry.key).copied().unwrap_or(0);
                BibSourceRow {
                    entry,
                    meta,
                    cite_count,
                }
            })
            .collect();
        rows.sort_by(|a, b| b.cite_count.cmp(&a.cite_count));
        rows
    }

    fn insert_citation_into_active_editor(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bibliography_studio_open = false;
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
        let bib_path = ws_root.join("references.bib");
        if let Ok(raw) = std::fs::read_to_string(&bib_path) {
            Self::sync_bib_backup(&ws_root);
            let updated = remove_bibtex_entry(&raw, key);
            let _ = std::fs::write(&bib_path, updated);
            Self::sync_bib_backup(&ws_root);
            cx.notify();
        }
    }
}
