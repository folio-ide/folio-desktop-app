use super::{AssetCatalogItem, AssetsFormatFilter, AssetsUsageFilter, CARD_WIDTH};
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, h_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, ClipboardItem, Context, ElementId, FontWeight, ImageSource,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, RenderImage, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, img, px,
};
use std::sync::Arc;

impl FolioShell {
    pub(super) fn render_assets_catalog_header(
        &self,
        count: usize,
        all_usage: usize,
        in_use_count: usize,
        unused_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let title = self.t(&LocalizedMessage::new(keys::IDE_NAV_ASSETS));
        let all_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_ALL));
        let raster_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_RASTER));
        let vector_lbl = self.t(&LocalizedMessage::new(keys::IDE_ASSETS_FILTER_VECTOR));
        let usage_all_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_ALL).with_arg("count", all_usage as i64),
        );
        let usage_used_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_IN_USE)
                .with_arg("count", in_use_count as i64),
        );
        let usage_unused_lbl = self.t(
            &LocalizedMessage::new(keys::ASSETS_USAGE_UNUSED)
                .with_arg("count", unused_count as i64),
        );
        let bring_lbl = self.t(&LocalizedMessage::new(keys::ASSETS_IMPORT_BUTTON));
        let active_fmt_label = match self.assets_catalog.format_filter {
            AssetsFormatFilter::All => all_lbl.clone(),
            AssetsFormatFilter::Raster => raster_lbl.clone(),
            AssetsFormatFilter::Vector => vector_lbl.clone(),
        };
        let active_fmt = self.assets_catalog.format_filter;
        let shell_ent = cx.entity();

        div()
            .w_full()
            .px_5()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::Image)
                            .small()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(title),
                    )
                    .child(Tag::secondary().xsmall().child(count.to_string())),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        ButtonGroup::new("assets-catalog-usage-group")
                            .outline()
                            .compact()
                            .multiple(false)
                            .child(
                                Button::new("assets-usage-all")
                                    .xsmall()
                                    .label(usage_all_lbl)
                                    .selected(self.assets_catalog.usage_filter == AssetsUsageFilter::All),
                            )
                            .child(
                                Button::new("assets-usage-in-use")
                                    .xsmall()
                                    .label(usage_used_lbl)
                                    .selected(
                                        self.assets_catalog.usage_filter == AssetsUsageFilter::InUse,
                                    ),
                            )
                            .child(
                                Button::new("assets-usage-unused")
                                    .xsmall()
                                    .label(usage_unused_lbl)
                                    .selected(
                                        self.assets_catalog.usage_filter == AssetsUsageFilter::Unused,
                                    ),
                            )
                            .on_click(cx.listener(|this, selected: &Vec<usize>, _, cx| {
                                if let Some(&idx) = selected.first() {
                                    this.assets_catalog.usage_filter = match idx {
                                        1 => AssetsUsageFilter::InUse,
                                        2 => AssetsUsageFilter::Unused,
                                        _ => AssetsUsageFilter::All,
                                    };
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Button::new("assets-format-filter-btn")
                            .outline()
                            .small()
                            .icon(LucideIcon::SlidersHorizontal)
                            .label(active_fmt_label)
                            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                                let sh1 = shell_ent.clone();
                                let sh2 = shell_ent.clone();
                                let sh3 = shell_ent.clone();
                                menu.item(
                                    PopupMenuItem::new(all_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::All)
                                        .on_click(move |_, _, cx| {
                                            sh1.update(cx, |s, cx| {
                                                s.assets_catalog.format_filter = AssetsFormatFilter::All;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(raster_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::Raster)
                                        .on_click(move |_, _, cx| {
                                            sh2.update(cx, |s, cx| {
                                                s.assets_catalog.format_filter = AssetsFormatFilter::Raster;
                                                cx.notify();
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(vector_lbl.clone())
                                        .checked(active_fmt == AssetsFormatFilter::Vector)
                                        .on_click(move |_, _, cx| {
                                            sh3.update(cx, |s, cx| {
                                                s.assets_catalog.format_filter = AssetsFormatFilter::Vector;
                                                cx.notify();
                                            });
                                        }),
                                )
                            }),
                    )
                    .child(
                        div().w(px(190.0)).child(
                            Input::new(&self.assets_catalog.filter_input)
                                .small()
                                .prefix(Icon::new(LucideIcon::Search).xsmall()),
                        ),
                    )
                    .child(
                        Button::new("assets-bring-image")
                            .primary()
                            .small()
                            .icon(LucideIcon::Plus)
                            .label(bring_lbl)
                            .on_click(cx.listener(|this, _, win, cx| {
                                this.start_pick_and_import_image("assets", false, win, cx);
                            })),
                    ),
            )
    }

    #[expect(clippy::too_many_lines, clippy::too_many_arguments)]
    pub(super) fn render_asset_card(
        &self,
        ix: usize,
        item: &AssetCatalogItem,
        usages: Vec<String>,
        cached_thumb: Option<Arc<RenderImage>>,
        decode_failed: bool,
        copy_lbl: SharedString,
        delete_lbl: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let abs_for_preview = item.abs_path.clone();
        let rel_for_copy = item.rel_path.clone();
        let item_for_del = item.clone();
        let usages_for_del = usages.clone();
        let dims_label = item
            .dimensions
            .map_or_else(|| "—".to_owned(), |(w, h)| format!("{w}×{h}"));
        let size_label = format_asset_size(item.size_bytes);
        let usage_badge = if usages.is_empty() {
            Tag::secondary()
                .xsmall()
                .child(self.t(&LocalizedMessage::new(keys::ASSETS_USAGE_BADGE_UNUSED)))
        } else {
            Tag::primary().xsmall().child(
                self.t(
                    &LocalizedMessage::new(keys::ASSETS_USAGE_BADGE_USED)
                        .with_arg("count", usages.len() as i64),
                ),
            )
        };

        let thumb_el: AnyElement = if item.is_vector {
            img(item.abs_path.clone())
                .max_w(px(192.0))
                .max_h(px(120.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if let Some(image) = cached_thumb {
            img(ImageSource::Render(image))
                .max_w(px(192.0))
                .max_h(px(120.0))
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if decode_failed {
            Icon::new(LucideIcon::Image)
                .large()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        } else {
            div()
                .w(px(140.0))
                .h(px(88.0))
                .rounded(cx.theme().radius)
                .bg(cx.theme().skeleton.opacity(0.45))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(LucideIcon::Image)
                        .small()
                        .text_color(cx.theme().muted_foreground.opacity(0.6)),
                )
                .into_any_element()
        };

        div()
            .id(ElementId::Name(format!("asset-card-{ix}").into()))
            .w(px(CARD_WIDTH))
            .flex_shrink_0()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .overflow_hidden()
            .v_flex()
            .hover(|s| s.border_color(cx.theme().primary.opacity(0.6)))
            .child(
                div()
                    .id(ElementId::Name(format!("asset-thumb-{ix}").into()))
                    .w_full()
                    .h(px(136.0))
                    .bg(cx.theme().muted.opacity(0.55))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_2()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.image_viewer_zoom = 1.0;
                        this.image_viewer_pan = gpui_kit::gpui::Point::default();
                        this.preview_image_path = Some(abs_for_preview.clone());
                        cx.notify();
                    }))
                    .child(thumb_el),
            )
            .child(
                div()
                    .w_full()
                    .p_2p5()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(SharedString::from(item.file_name.clone())),
                            )
                            .child(Tag::secondary().xsmall().child(item.format_badge.clone())),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(SharedString::from(item.rel_path.clone())),
                            )
                            .child(usage_badge),
                    )
                    .child(
                        div()
                            .w_full()
                            .pt_0p5()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{dims_label} · {size_label}")),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(
                                        Button::new(("asset-copy-path", ix))
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::Copy)
                                            .tooltip(copy_lbl)
                                            .on_click(move |_, _, app| {
                                                app.write_to_clipboard(ClipboardItem::new_string(
                                                    rel_for_copy.clone(),
                                                ));
                                            }),
                                    )
                                    .child(
                                        Button::new(("asset-delete", ix))
                                            .ghost()
                                            .xsmall()
                                            .icon(LucideIcon::Trash)
                                            .tooltip(delete_lbl)
                                            .on_click(cx.listener(move |this, _, win, cx| {
                                                this.request_delete_asset(
                                                    &item_for_del,
                                                    &usages_for_del,
                                                    win,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}

fn format_asset_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        #[expect(clippy::cast_precision_loss)]
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{mb:.1} MB")
    }
}
