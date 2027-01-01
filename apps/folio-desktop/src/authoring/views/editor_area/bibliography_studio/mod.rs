//! Dedicated Bibliography Studio view for managing `references.bib` sources and citations.

mod dialog;
mod sources;

use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::gpui::{
    AppContext as _, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div,
    px,
};
use folio_authoring::workspace::BibSourceRow;

use crate::shell::FolioShell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BibFilter {
    All,
    Cited,
    Uncited,
}

/// State for the Bibliography Studio view and `references.bib` backup prompt.
pub(crate) struct BibliographyState {
    pub(crate) open: bool,
    pub(crate) filter: BibFilter,
    pub(crate) search_input: Option<gpui_kit::gpui::Entity<InputState>>,
    pub(crate) backup_prompted: bool,
    pub(crate) rows: Vec<BibSourceRow>,
    pub(crate) bib_exists: bool,
    pub(crate) bib_has_backup: bool,
    pub(crate) refresh_gen: u64,
}

impl Default for BibliographyState {
    fn default() -> Self {
        Self {
            open: false,
            filter: BibFilter::All,
            search_input: None,
            backup_prompted: false,
            rows: Vec::new(),
            bib_exists: true,
            bib_has_backup: false,
            refresh_gen: 0,
        }
    }
}

impl FolioShell {
    pub(crate) fn open_bibliography_studio(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_open = false;
        self.project_settings_open = false;
        self.assets_catalog.open = false;
        self.diagrams.open = false;
        self.charts.open = false;
        self.doc_viewer.open = false;
        self.bibliography.open = true;
        if self.bibliography.search_input.is_none() {
            let ph = self.t(&LocalizedMessage::new(keys::BIB_STUDIO_SEARCH_PLACEHOLDER));
            self.bibliography.search_input = Some(cx.new(|cx| InputState::new(window, cx).placeholder(ph)));
        }
        self.refresh_bibliography_async(cx);
        cx.notify();
    }

    pub(in crate::authoring::views) fn render_bibliography_studio(
        &self,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let rows = &self.bibliography.rows;
        let total_count = rows.len();
        let cited_count = rows.iter().filter(|r| r.cite_count > 0).count();
        let uncited_count = total_count.saturating_sub(cited_count);

        let query = self
            .bibliography.search_input
            .as_ref()
            .map(|inp| inp.read(cx).value().trim().to_ascii_lowercase())
            .unwrap_or_default();
        let filtered: Vec<&BibSourceRow> = rows
            .iter()
            .filter(|row| match self.bibliography.filter {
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
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_ALL)
                .with_arg("count", total_count as i64),
        );
        let cited_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_CITED)
                .with_arg("count", cited_count as i64),
        );
        let uncited_lbl = self.t(
            &LocalizedMessage::new(keys::BIB_STUDIO_FILTER_UNCITED)
                .with_arg("count", uncited_count as i64),
        );
        let selected_tab = match self.bibliography.filter {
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
        if let Some(search_inp) = self.bibliography.search_input.as_ref() {
            filter_bar = filter_bar.child(
                div().w(px(280.)).child(
                    Input::new(search_inp)
                        .small()
                        .prefix(Icon::new(LucideIcon::Search).size(px(14.)))
                        .cleanable(true),
                ),
            );
        }
        let filter_bar = filter_bar.child(
            ButtonGroup::new("bib-studio-filter-group")
                .outline()
                .compact()
                .multiple(false)
                .child(
                    Button::new("bib-filter-all")
                        .xsmall()
                        .label(all_lbl)
                        .selected(selected_tab == 0),
                )
                .child(
                    Button::new("bib-filter-cited")
                        .xsmall()
                        .label(cited_lbl)
                        .selected(selected_tab == 1),
                )
                .child(
                    Button::new("bib-filter-uncited")
                        .xsmall()
                        .label(uncited_lbl)
                        .selected(selected_tab == 2),
                )
                .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                    if let Some(&idx) = selected.first() {
                        this.bibliography.filter = match idx {
                            1 => BibFilter::Cited,
                            2 => BibFilter::Uncited,
                            _ => BibFilter::All,
                        };
                        cx.notify();
                    }
                })),
        );

        let list_content = if !self.bibliography.bib_exists && self.bibliography.bib_has_backup {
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
            let mut list = v_flex().w_full().gap(px(8.));

            for (ix, row) in filtered.iter().enumerate() {
                list = list.child(self.render_bib_source_row(ix, row, cx));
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
}
