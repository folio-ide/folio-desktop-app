use crate::shell::FolioShell;
use folio_authoring::charts::ChartBundleEntry;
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
    pub(super) fn render_charts_gallery_view(
        &self,
        entries: Vec<ChartBundleEntry>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("charts-gallery-scroll")
            .size_full()
            .overflow_y_scrollbar()
            .p_5()
            .v_flex()
            .gap_4()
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
                            .child("assets/charts/"),
                    )
                    .child(Tag::secondary().xsmall().child(entries.len().to_string())),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                        let name = entry.name.clone();
                        let ext = entry
                            .image_path
                            .as_ref()
                            .and_then(|p| p.extension())
                            .and_then(|e| e.to_str())
                            .unwrap_or("JSON")
                            .to_ascii_uppercase();
                        let thumb: AnyElement = if let Some(ref img_path) = entry.image_path {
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
                                    Icon::new(LucideIcon::ChartBar)
                                        .small()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .into_any_element()
                        };
                        let entry_load = entry.clone();
                        let entry_del = entry;
                        div()
                            .id(("charts-gallery-card", idx))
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
                                this.load_chart_bundle(entry_load.clone(), window, cx);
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
                                            .child(name),
                                    )
                                    .child(Tag::secondary().xsmall().child(ext))
                                    .child(
                                        Button::new(("charts-gallery-del", idx))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(LucideIcon::Trash).xsmall())
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.delete_chart_bundle_action(
                                                    entry_del.clone(),
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }
}
