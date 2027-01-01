use super::svg::scaled_diagram_box;
use crate::shell::FolioShell;
use folio_authoring::workspace::DiagramBundleEntry;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, img,
    px,
};

impl FolioShell {
    pub(super) fn render_zoomable_diagram_canvas(
        scroll_id: &'static str,
        path: &std::path::Path,
        dims: Option<(f32, f32)>,
        zoom_pct: u16,
        cx: &gpui_kit::gpui::App,
    ) -> AnyElement {
        let (disp_w, disp_h) = scaled_diagram_box(dims, zoom_pct);
        div()
            .id(scroll_id)
            .size_full()
            .overflow_scrollbar()
            .child(
                div()
                    .w_full()
                    .p_6()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .p_4()
                            .rounded(cx.theme().radius_lg)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(gpui_kit::gpui::rgb(0x00FF_FFFF))
                            .shadow_sm()
                            .overflow_hidden()
                            .child(
                                img(path.to_path_buf())
                                    .w(px(disp_w))
                                    .h(px(disp_h))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    ),
            )
            .into_any_element()
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_diagrams_gallery_view(
        entries: Vec<DiagramBundleEntry>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("diagrams-gallery-scroll")
            .size_full()
            .overflow_y_scrollbar()
            .p_5()
            .v_flex()
            .gap_4()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(LucideIcon::Folder)
                                    .small()
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child("assets/diagrams/"),
                            )
                            .child(Tag::secondary().xsmall().child(entries.len().to_string())),
                    )
                    .child(
                        Button::new("diagrams-gallery-drawio-btn")
                            .outline()
                            .xsmall()
                            .icon(LucideIcon::ExternalLink)
                            .label("draw.io")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_drawio_action(None, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                        let display_name = entry.name.clone();
                        let src_tag = entry
                            .source_ext
                            .as_deref()
                            .map(str::to_ascii_uppercase)
                            .unwrap_or_default();
                        let img_tag = entry
                            .image_path
                            .as_ref()
                            .and_then(|p| p.extension())
                            .and_then(|e| e.to_str())
                            .map(str::to_ascii_uppercase)
                            .unwrap_or_default();
                        let badge = match (src_tag.is_empty(), img_tag.is_empty()) {
                            (false, false) if src_tag != img_tag => format!("{src_tag} · {img_tag}"),
                            (false, _) => src_tag,
                            (_, false) => img_tag,
                            _ => "DIR".to_owned(),
                        };
                        let thumb: AnyElement = if entry.source_ext.as_deref() == Some("drawio")
                            && entry.image_path.is_none()
                        {
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(LucideIcon::GitFork)
                                        .small()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .into_any_element()
                        } else if let Some(ref img_path) = entry.image_path {
                            img(img_path.clone())
                                .w(px(156.0))
                                .h(px(96.0))
                                .object_fit(ObjectFit::Contain)
                                .into_any_element()
                        } else {
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(LucideIcon::FileCode)
                                        .small()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .into_any_element()
                        };
                        let entry_for_load = entry.clone();
                        let entry_for_del = entry;
                        div()
                            .id(("diagrams-gallery-card", idx))
                            .w(px(184.0))
                            .p_2()
                            .rounded(cx.theme().radius_lg)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().background)
                            .hover(|s| s.border_color(cx.theme().primary))
                            .cursor_pointer()
                            .v_flex()
                            .gap_2()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.load_diagram_bundle(entry_for_load.clone(), window, cx);
                            }))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(104.0))
                                    .p_1()
                                    .rounded(cx.theme().radius)
                                    .bg(gpui_kit::gpui::rgb(0x00FF_FFFF))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(thumb),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(display_name),
                                    )
                                    .child(Tag::secondary().xsmall().child(badge))
                                    .child(
                                        Button::new(("diagrams-gallery-del", idx))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(LucideIcon::Trash).xsmall())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.delete_diagram_bundle_action(
                                                    entry_for_del.clone(),
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_diagrams_empty_card(
        &self,
        dir_exists: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ws_dir_missing = self.workspace.is_some() && !dir_exists;
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                div()
                    .w_full()
                    .max_w(px(460.0))
                    .p_6()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .shadow_sm()
                    .v_flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .w(px(40.0))
                            .h(px(40.0))
                            .rounded_full()
                            .bg(cx.theme().primary.opacity(0.12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(LucideIcon::GitFork)
                                    .small()
                                    .text_color(cx.theme().primary),
                            ),
                    )
                    .child(
                        div()
                            .v_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .text_center()
                                    .child(self.t(&LocalizedMessage::new(keys::IDE_NAV_DIAGRAMS))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .text_center()
                                    .child(self.t(&LocalizedMessage::new(
                                        keys::IDE_DIAGRAMS_EMPTY_PREVIEW,
                                    ))),
                            ),
                    )
                    .children(ws_dir_missing.then(|| {
                        Button::new("diagrams-empty-create-dir-btn")
                            .outline()
                            .small()
                            .icon(LucideIcon::FolderPlus)
                            .label(self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_CREATE_DIR)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.create_diagrams_dir(cx);
                            }))
                    }))
                    .child(
                        div()
                            .w_full()
                            .p_3()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().muted.opacity(0.55))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(cx.theme().foreground)
                                            .child("draw.io"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(&LocalizedMessage::new(
                                                keys::IDE_DIAGRAMS_DRAWIO_TIP,
                                            ))),
                                    ),
                            )
                            .child(
                                Button::new("diagrams-empty-drawio-btn")
                                    .outline()
                                    .xsmall()
                                    .icon(LucideIcon::ExternalLink)
                                    .label("draw.io")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_drawio_action(None, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
