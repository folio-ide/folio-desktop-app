use crate::shell::FolioShell;
use folio_kernel::BibEntry;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};
use gpui_kit::gpui::{AppContext as _, Context, ParentElement as _, Styled as _, Window, div, px};

impl FolioShell {
    pub(super) fn open_add_bib_source_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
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
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .child(div().flex_1().child(Input::new(&v)))
                                .child(div().w(px(100.)).child(Input::new(&y))),
                        ),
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
                                                let existing = std::fs::read_to_string(&bib_path)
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
