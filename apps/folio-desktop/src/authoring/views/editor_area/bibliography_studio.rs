//! Dedicated Bibliography Studio view for managing `references.bib` sources and citations.

use std::collections::HashMap;
use std::path::Path;

use folio_kernel::{
    BibEntry, BibEntryMetadata, extract_bib_metadata, extract_citation_hits, parse_bibtex_entries,
    remove_bibtex_entry,
};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{
    Anchor, AppContext as _, ClipboardItem, Context, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Styled as _, Window, div, px,
};

use crate::shell::FolioShell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BibFilter {
    All,
    Cited,
    Uncited,
}

#[derive(Debug, Clone)]
struct BibSourceRow {
    entry: BibEntry,
    meta: BibEntryMetadata,
    cite_count: usize,
}

impl FolioShell {
    pub(crate) fn open_bibliography_studio(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_open = false;
        self.project_settings_open = false;
        self.assets_catalog_open = false;
        self.diagrams_studio_open = false;
        self.doc_viewer_open = false;
        self.bibliography_studio_open = true;
        if self.bib_search_input.is_none() {
            let ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_SEARCH_PLACEHOLDER));
            self.bib_search_input = Some(cx.new(|cx| InputState::new(window, cx).placeholder(ph)));
        }
        cx.notify();
    }

    pub(super) fn render_bibliography_studio(
        &self,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let rows = self.collect_bib_source_rows();
        let total_count = rows.len();
        let cited_count = rows.iter().filter(|r| r.cite_count > 0).count();
        let uncited_count = total_count.saturating_sub(cited_count);

        let query = self
            .bib_search_input
            .as_ref()
            .map(|inp| inp.read(cx).value().trim().to_ascii_lowercase())
            .unwrap_or_default();
        let filtered: Vec<BibSourceRow> = rows
            .into_iter()
            .filter(|row| match self.bib_filter {
                BibFilter::All => true,
                BibFilter::Cited => row.cite_count > 0,
                BibFilter::Uncited => row.cite_count == 0,
            })
            .filter(|row| {
                if query.is_empty() {
                    return true;
                }
                row.entry.key.to_ascii_lowercase().contains(&query)
                    || row.meta.title.to_ascii_lowercase().contains(&query)
                    || row.meta.author.to_ascii_lowercase().contains(&query)
                    || row.meta.venue.to_ascii_lowercase().contains(&query)
                    || row.meta.year.to_ascii_lowercase().contains(&query)
            })
            .collect();

        let title = self.t(&LocalizedMessage::new(keys::IDE_NAV_BIBLIOGRAPHY));
        let subtitle = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_SUBTITLE));
        let use_other_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_USE_OTHER_BIB));
        let add_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_SOURCE));
        let all_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_ALL).with_arg("count", total_count as i64),
        );
        let cited_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_CITED)
                .with_arg("count", cited_count as i64),
        );
        let uncited_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_UNCITED)
                .with_arg("count", uncited_count as i64),
        );
        let selected_tab = match self.bib_filter {
            BibFilter::All => 0,
            BibFilter::Cited => 1,
            BibFilter::Uncited => 2,
        };

        let header = h_flex()
            .w_full()
            .justify_between()
            .items_start()
            .gap(px(16.))
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        Button::new("bib-studio-use-other")
                            .outline()
                            .label(use_other_lbl)
                            .on_click(cx.listener(|this, _, win, cx| {
                                this.start_import_bibtex_flow(win, cx);
                            })),
                    )
                    .child(
                        Button::new("bib-studio-add-source")
                            .primary()
                            .icon(LucideIcon::Plus)
                            .label(add_lbl)
                            .on_click(cx.listener(|this, _, win, cx| {
                                this.open_add_bib_source_dialog(win, cx);
                            })),
                    ),
            );

        let mut filter_bar = h_flex().w_full().items_center().gap(px(12.));
        if let Some(search_inp) = self.bib_search_input.as_ref() {
            filter_bar = filter_bar.child(
                div().w(px(280.)).child(
                    Input::new(search_inp)
                        .prefix(Icon::new(LucideIcon::Search).size(px(14.)))
                        .cleanable(true),
                ),
            );
        }
        let filter_bar = filter_bar.child(
                TabBar::new("bib-studio-filter-tabs")
                    .segmented()
                    .selected_index(selected_tab)
                    .on_click(cx.listener(|this, idx: &usize, _, cx| {
                        this.bib_filter = match *idx {
                            1 => BibFilter::Cited,
                            2 => BibFilter::Uncited,
                            _ => BibFilter::All,
                        };
                        cx.notify();
                    }))
                    .child(Tab::new().label(all_lbl))
                    .child(Tab::new().label(cited_lbl))
                    .child(Tab::new().label(uncited_lbl)),
            );

        let list_content = if let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf())
            && !ws_root.join("references.bib").exists()
            && Self::has_bib_backup(&ws_root)
        {
            let sh = cx.entity();
            let sh2 = cx.entity();
            let missing_title = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_MISSING_TITLE));
            let missing_desc = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_MISSING_DETAIL));
            let restore_lbl = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_RESTORE));
            let create_lbl = self.t(&LocalizedMessage::new(keys::BIB_BACKUP_CREATE_EMPTY));
            v_flex()
                .w_full()
                .p(px(16.))
                .gap(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(missing_title),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(missing_desc),
                )
                .child(
                    h_flex()
                        .gap(px(8.))
                        .child(
                            Button::new("bib-studio-restore-backup")
                                .primary()
                                .small()
                                .label(restore_lbl)
                                .on_click(move |_, win, cx| {
                                    sh.update(cx, |s, cx| s.restore_bib_from_backup(win, cx));
                                }),
                        )
                        .child(
                            Button::new("bib-studio-create-empty")
                                .outline()
                                .small()
                                .label(create_lbl)
                                .on_click(move |_, _, cx| {
                                    sh2.update(cx, |s, cx| s.create_empty_bib_file(cx));
                                }),
                        ),
                )
                .into_any_element()
        } else if filtered.is_empty() {
            div()
                .w_full()
                .py(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child(self.t(&LocalizedMessage::new(keys::BIB_STUDIO_EMPTY)))
                .into_any_element()
        } else {
            let mut list = v_flex()
                .w_full()
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .overflow_hidden();

            for (ix, row) in filtered.iter().enumerate() {
                list = list.child(self.render_bib_source_row(ix, row, ix > 0, cx));
            }
            list.into_any_element()
        };

        v_flex()
            .size_full()
            .min_h_0()
            .p(px(24.))
            .gap(px(16.))
            .overflow_y_scrollbar()
            .child(header)
            .child(filter_bar)
            .child(list_content)
    }

    fn render_bib_source_row(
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
                                                s.insert_citation_into_active_editor(
                                                    &k2, win, cx,
                                                );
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

    fn collect_bib_source_rows(&self) -> Vec<BibSourceRow> {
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

    fn open_add_bib_source_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let title_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_TITLE));
        let key_ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_KEY));
        let title_ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_FIELD_TITLE));
        let author_ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_AUTHOR));
        let venue_ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_VENUE));
        let year_ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_YEAR));
        let confirm_lbl = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_ADD_CONFIRM));
        let cancel_lbl = self.t(&LocalizedMessage::new(keys::BIB_IMPORT_CANCEL));

        let key_in = cx.new(|cx| InputState::new(window, cx).placeholder(key_ph));
        let title_in = cx.new(|cx| InputState::new(window, cx).placeholder(title_ph));
        let author_in = cx.new(|cx| InputState::new(window, cx).placeholder(author_ph));
        let venue_in = cx.new(|cx| InputState::new(window, cx).placeholder(venue_ph));
        let year_in = cx.new(|cx| InputState::new(window, cx).placeholder(year_ph));
        let shell_ent = cx.entity();

        window.open_dialog(cx, move |dialog, _, _| {
            let k = key_in.clone();
            let t = title_in.clone();
            let a = author_in.clone();
            let v = venue_in.clone();
            let y = year_in.clone();
            let sh = shell_ent.clone();
            let k_save = key_in.clone();
            let t_save = title_in.clone();
            let a_save = author_in.clone();
            let v_save = venue_in.clone();
            let y_save = year_in.clone();

            dialog
                .w(px(460.))
                .title(title_lbl.clone())
                .child(
                    v_flex()
                        .gap(px(10.))
                        .child(Input::new(&k))
                        .child(Input::new(&t))
                        .child(Input::new(&a))
                        .child(h_flex().gap(px(10.)).child(div().flex_1().child(Input::new(&v))).child(div().w(px(100.)).child(Input::new(&y)))),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("bib-add-cancel")
                                .ghost()
                                .label(cancel_lbl.clone())
                                .on_click(|_, win, cx| {
                                    win.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("bib-add-confirm")
                                .primary()
                                .label(confirm_lbl.clone())
                                .on_click(move |_, win, cx| {
                                    let key = k_save.read(cx).value().trim().to_owned();
                                    let ttl = t_save.read(cx).value().trim().to_owned();
                                    let aut = a_save.read(cx).value().trim().to_owned();
                                    let ven = v_save.read(cx).value().trim().to_owned();
                                    let yr = y_save.read(cx).value().trim().to_owned();
                                    if !key.is_empty() && !ttl.is_empty() {
                                        let entry = BibEntry {
                                            kind: "article".to_owned(),
                                            key: key.clone(),
                                            raw: format!(
                                                "@article{{{key},\n  title = {{{ttl}}},\n  author = {{{aut}}},\n  journal = {{{ven}}},\n  year = {{{yr}}}\n}}"
                                            ),
                                        };
                                        sh.update(cx, |s, cx| {
                                            if let Some(ws_root) =
                                                s.workspace.as_ref().map(|w| w.root().to_path_buf())
                                            {
                                                let bib_path = ws_root.join("references.bib");
                                                let existing =
                                                    std::fs::read_to_string(&bib_path)
                                                        .unwrap_or_default();
                                                let updated = folio_kernel::append_bibtex_entries(
                                                    &existing,
                                                    &[entry],
                                                );
                                                if std::fs::write(&bib_path, updated).is_ok() {
                                                    Self::sync_bib_backup(&ws_root);
                                                }
                                                cx.notify();
                                            }
                                        });
                                    }
                                    win.close_dialog(cx);
                                }),
                        ),
                )
        });
    }
}
