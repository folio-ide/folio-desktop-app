use super::super::super::*;
use super::render_section_header;
use super::render_section_row;
use folio_settings::i18n::locales::keys;
use gpui_kit::component::list::ListItem;
use gpui_kit::gpui::ClickEvent;

impl FolioShell {
    pub(in crate::shell::render::home) fn render_home_styles(
        &self,
        max_w: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = self.t(&LocalizedMessage::new(keys::HOME_NAV_STYLES));
        let lang = self.default_document_language();

        let action = Button::new("home-styles-settings")
            .outline()
            .small()
            .label(self.t(&LocalizedMessage::new(keys::HOME_NAV_SETTINGS)))
            .on_click(cx.listener(|this, _, win, cx| {
                this.settings_category = SettingsCategory::Appearance;
                this.toggle_settings(&ClickEvent::default(), win, cx);
            }));

        let list = div()
            .w_full()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_hidden()
            .v_flex()
            .children(self.available_style_packs.iter().map(|preset| {
                let pid = preset.id.clone();
                let subtitle = format!("{} · {}", preset.paper.to_uppercase(), preset.margin);
                ListItem::new(SharedString::from(format!("home-style-{pid}")))
                    .py_2p5()
                    .px_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .on_click(cx.listener(move |this, _, win, cx| {
                        this.open_home_style_pack(&pid, lang, win, cx);
                    }))
                    .child(render_section_row(preset.label.clone(), subtitle, false, cx))
            }));

        div()
            .w_full()
            .max_w(px(max_w))
            .v_flex()
            .gap_4()
            .child(render_section_header(title, action, cx))
            .child(list)
    }

}
