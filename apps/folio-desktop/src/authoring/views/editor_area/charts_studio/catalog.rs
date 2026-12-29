use super::{ChartCatalogPreset, ChartsViewMode};
use crate::shell::FolioShell;
use folio_authoring::charts::{ChartKind, ChartSpec, ChartThemePreset, render_chart_svg, scan_chart_bundles};
use folio_authoring::workspace::write_temp_diagram_preview;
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
use gpui_kit::prelude::FluentBuilder as _;

pub(super) fn catalog_presets() -> Vec<ChartCatalogPreset> {
    vec![
        ChartCatalogPreset {
            id: "bar",
            title: "Bar Chart",
            subtitle: "Grouped vertical bars for comparing categories",
            kind: ChartKind::Bar,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "bar-stacked",
            title: "Stacked Bar",
            subtitle: "Stacked vertical bars showing part-to-whole totals",
            kind: ChartKind::Bar,
            stacked: true,
            donut: false,
        },
        ChartCatalogPreset {
            id: "line",
            title: "Line Chart",
            subtitle: "Continuous trends and multi-series comparisons",
            kind: ChartKind::Line,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "area",
            title: "Area Chart",
            subtitle: "Filled curves highlighting volume over time",
            kind: ChartKind::Area,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "pie",
            title: "Pie Chart",
            subtitle: "Circular proportions across categories",
            kind: ChartKind::Pie,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "donut",
            title: "Donut Chart",
            subtitle: "Ring chart with clean central cutout",
            kind: ChartKind::Pie,
            stacked: false,
            donut: true,
        },
        ChartCatalogPreset {
            id: "radar",
            title: "Radar Chart",
            subtitle: "Multi-axis spider comparison across metrics",
            kind: ChartKind::Radar,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "candlestick",
            title: "Candlestick",
            subtitle: "OHLC financial / range intervals",
            kind: ChartKind::Candlestick,
            stacked: false,
            donut: false,
        },
        ChartCatalogPreset {
            id: "sankey",
            title: "Sankey Flow",
            subtitle: "Weighted flow paths between stages",
            kind: ChartKind::Sankey,
            stacked: false,
            donut: false,
        },
    ]
}

impl FolioShell {
    pub(super) fn ensure_chart_catalog_thumbs(&mut self) {
        if !self.charts.catalog_thumbs.is_empty() {
            return;
        }
        let mut thumbs = Vec::new();
        for preset in catalog_presets() {
            let mut spec = ChartSpec::sample(preset.kind);
            spec.stacked = preset.stacked;
            spec.donut = preset.donut;
            spec.title = String::new();
            spec.subtitle = String::new();
            spec.x_label = String::new();
            spec.y_label = String::new();
            spec.show_legend = false;
            spec.width_px = 320;
            spec.height_px = 200;
            spec.theme = ChartThemePreset::LightPublication;
            if let Ok(svg) = render_chart_svg(&spec)
                && let Ok(path) = write_temp_diagram_preview(svg.as_bytes(), "svg")
            {
                thumbs.push((preset, path));
            }
        }
        self.charts.catalog_thumbs = thumbs;
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_charts_catalog_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let saved_entries = self
            .workspace
            .as_ref()
            .map_or(Vec::new(), |ws| scan_chart_bundles(ws.root()).1);

        div()
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .px_5()
                    .py_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                Icon::new(LucideIcon::ChartBar)
                                    .small()
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                div()
                                    .v_flex()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child(self.t(&LocalizedMessage::new(
                                                keys::IDE_CHARTS_CATALOG_TITLE,
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(self.t(&LocalizedMessage::new(
                                                keys::IDE_CHARTS_CATALOG_SUB,
                                            ))),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .when(self.charts.preview_path.is_some(), |d| {
                                d.child(
                                    Button::new("charts-resume-editor")
                                        .outline()
                                        .xsmall()
                                        .label("Current Chart")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.charts.view_mode = ChartsViewMode::Editor;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("charts-catalog-close")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::X)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.charts.open = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("charts-catalog-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_6()
                    .v_flex()
                    .gap_6()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .children(self.charts.catalog_thumbs.iter().enumerate().map(
                                |(idx, (preset, thumb_path))| {
                                    let preset_click = preset.clone();
                                    div()
                                        .id(("charts-catalog-card", idx))
                                        .w(px(232.0))
                                        .p_3()
                                        .rounded(cx.theme().radius_lg)
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(cx.theme().background)
                                        .hover(|s| s.border_color(cx.theme().primary))
                                        .cursor_pointer()
                                        .v_flex()
                                        .gap_2p5()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_chart_from_preset(&preset_click, window, cx);
                                        }))
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(130.0))
                                                .p_1p5()
                                                .rounded(cx.theme().radius)
                                                .bg(gpui_kit::gpui::rgb(0x00FF_FFFF))
                                                .border_1()
                                                .border_color(cx.theme().border.opacity(0.6))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .overflow_hidden()
                                                .child(
                                                    img(thumb_path.clone())
                                                        .w(px(200.0))
                                                        .h(px(120.0))
                                                        .object_fit(ObjectFit::Contain),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .v_flex()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .h_flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(cx.theme().foreground)
                                                                .child(preset.title),
                                                        )
                                                        .child(
                                                            Tag::secondary()
                                                                .xsmall()
                                                                .child(preset.kind.label()),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(preset.subtitle),
                                                ),
                                        )
                                },
                            )),
                    )
                    .when(!saved_entries.is_empty(), |container| {
                        container.child(self.render_charts_gallery_view(saved_entries, cx))
                    }),
            )
            .into_any_element()
    }
}
