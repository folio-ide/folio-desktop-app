use super::native_chart::render_native_gpui_chart;
use super::{ChartsRightTab, ChartsViewMode};
use crate::shell::FolioShell;
use folio_authoring::charts::{ChartKind, ChartOutputFormat, ChartThemePreset, scan_chart_bundles};
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(super) fn render_charts_header(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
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
                        Button::new("charts-back-catalog")
                            .outline()
                            .xsmall()
                            .icon(LucideIcon::ArrowLeft)
                            .label(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_BACK_CATALOG)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ensure_chart_catalog_thumbs();
                                this.charts.view_mode = ChartsViewMode::Catalog;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(self.charts.spec.kind.label()),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w(px(140.0)).child(
                            Input::new(&self.charts.filename_input)
                                .xsmall()
                                .cleanable(false),
                        ),
                    )
                    .child(
                        Button::new("charts-fmt-svg")
                            .outline()
                            .xsmall()
                            .when(self.charts.output_format == ChartOutputFormat::Svg, |b| {
                                b.primary()
                            })
                            .label("SVG")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.charts.output_format = ChartOutputFormat::Svg;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("charts-fmt-png")
                            .outline()
                            .xsmall()
                            .when(self.charts.output_format == ChartOutputFormat::Png, |b| {
                                b.primary()
                            })
                            .label("PNG")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.charts.output_format = ChartOutputFormat::Png;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("charts-download-btn")
                            .outline()
                            .xsmall()
                            .icon(LucideIcon::Download)
                            .label(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_DOWNLOAD_BTN)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.download_chart_file(window, cx);
                            })),
                    )
                    .child(
                        Button::new("charts-save-btn")
                            .primary()
                            .xsmall()
                            .icon(LucideIcon::Save)
                            .label(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_SAVE_BTN)))
                            .disabled(self.workspace.is_none())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_chart_to_assets(cx);
                            })),
                    )
                    .child(
                        Button::new("charts-close-btn")
                            .ghost()
                            .xsmall()
                            .icon(LucideIcon::X)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.charts.open = false;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_charts_inspector_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let spec = &self.charts.spec;
        let show_axes = matches!(
            spec.kind,
            ChartKind::Bar | ChartKind::Line | ChartKind::Area | ChartKind::Candlestick
        );

        div()
            .id("charts-inspector-scroll")
            .size_full()
            .v_flex()
            .overflow_y_scrollbar()
            .p_3p5()
            .gap_3p5()
            .border_r_1()
            .border_color(cx.theme().border)
            // 1. Titles & Axis Labels
            .child(
                div()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.charts.title_input).xsmall()))
                            .child(div().flex_1().child(Input::new(&self.charts.subtitle_input).xsmall())),
                    )
                    .when(show_axes, |d| {
                        d.child(
                            div()
                                .h_flex()
                                .gap_2()
                                .child(div().flex_1().child(Input::new(&self.charts.x_label_input).xsmall()))
                                .child(div().flex_1().child(Input::new(&self.charts.y_label_input).xsmall())),
                        )
                    }),
            )
            // 2. Per-Chart Independent Theme
            .child(
                div()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_THEME_LABEL))),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .children(ChartThemePreset::ALL.iter().copied().enumerate().map(
                                |(i, preset)| {
                                    let active =
                                        spec.theme == preset && spec.custom_palette.is_none();
                                    Button::new(("charts-theme", i))
                                        .outline()
                                        .xsmall()
                                        .when(active, |b| b.primary())
                                        .label(preset.label())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_chart_theme(preset, cx);
                                        }))
                                },
                            )),
                    ),
            )
            // 3. Export Size & Scale
            .child(
                div()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_SIZE_LABEL))),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().w(px(76.0)).child(Input::new(&self.charts.width_input).xsmall()))
                            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("×"))
                            .child(div().w(px(76.0)).child(Input::new(&self.charts.height_input).xsmall()))
                            .children([1.0_f32, 2.0, 3.0].into_iter().enumerate().map(|(i, s)| {
                                let active = (self.charts.export_scale - s).abs() < 0.05;
                                Button::new(("charts-scale", i))
                                    .outline()
                                    .xsmall()
                                    .when(active, |b| b.primary())
                                    .label(format!("{s:.0}x"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.charts.export_scale = s;
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
            // 4. Visual Style & Toggles
            .child(
                div()
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_STYLE_LABEL))),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(self.render_chart_toggle_btn(
                                "grid",
                                "Grid",
                                spec.show_grid,
                                cx.listener(|this, _, _, cx| {
                                    this.charts.spec.show_grid = !this.charts.spec.show_grid;
                                    this.render_chart_preview(cx);
                                }),
                            ))
                            .child(self.render_chart_toggle_btn(
                                "legend",
                                "Legend",
                                spec.show_legend,
                                cx.listener(|this, _, _, cx| {
                                    this.charts.spec.show_legend = !this.charts.spec.show_legend;
                                    this.render_chart_preview(cx);
                                }),
                            ))
                            .child(self.render_chart_toggle_btn(
                                "values",
                                "Values",
                                spec.show_values,
                                cx.listener(|this, _, _, cx| {
                                    this.charts.spec.show_values = !this.charts.spec.show_values;
                                    this.render_chart_preview(cx);
                                }),
                            ))
                            .when(
                                matches!(spec.kind, ChartKind::Line | ChartKind::Area),
                                |d| {
                                    d.child(self.render_chart_toggle_btn(
                                        "smooth",
                                        "Smooth",
                                        spec.smooth,
                                        cx.listener(|this, _, _, cx| {
                                            this.charts.spec.smooth = !this.charts.spec.smooth;
                                            if this.charts.spec.smooth {
                                                this.charts.spec.step = false;
                                            }
                                            this.render_chart_preview(cx);
                                        }),
                                    ))
                                    .child(self.render_chart_toggle_btn(
                                        "step",
                                        "Step",
                                        spec.step,
                                        cx.listener(|this, _, _, cx| {
                                            this.charts.spec.step = !this.charts.spec.step;
                                            if this.charts.spec.step {
                                                this.charts.spec.smooth = false;
                                            }
                                            this.render_chart_preview(cx);
                                        }),
                                    ))
                                },
                            )
                            .when(spec.kind == ChartKind::Bar, |d| {
                                d.child(self.render_chart_toggle_btn(
                                    "stacked",
                                    "Stacked",
                                    spec.stacked,
                                    cx.listener(|this, _, _, cx| {
                                        this.charts.spec.stacked = !this.charts.spec.stacked;
                                        this.render_chart_preview(cx);
                                    }),
                                ))
                                .child(self.render_chart_toggle_btn(
                                    "horizontal",
                                    "Horizontal",
                                    spec.horizontal,
                                    cx.listener(|this, _, _, cx| {
                                        this.charts.spec.horizontal =
                                            !this.charts.spec.horizontal;
                                        this.render_chart_preview(cx);
                                    }),
                                ))
                            })
                            .when(spec.kind == ChartKind::Area, |d| {
                                d.child(self.render_chart_toggle_btn(
                                    "stacked-area",
                                    "Stacked",
                                    spec.stacked,
                                    cx.listener(|this, _, _, cx| {
                                        this.charts.spec.stacked = !this.charts.spec.stacked;
                                        this.render_chart_preview(cx);
                                    }),
                                ))
                            })
                            .when(spec.kind == ChartKind::Pie, |d| {
                                d.child(self.render_chart_toggle_btn(
                                    "donut",
                                    "Donut",
                                    spec.donut,
                                    cx.listener(|this, _, _, cx| {
                                        this.charts.spec.donut = !this.charts.spec.donut;
                                        this.render_chart_preview(cx);
                                    }),
                                ))
                                .child(self.render_chart_toggle_btn(
                                    "spaced",
                                    "Spaced",
                                    spec.pad_angle > 0.001,
                                    cx.listener(|this, _, _, cx| {
                                        this.charts.spec.pad_angle =
                                            if this.charts.spec.pad_angle > 0.001 {
                                                0.0
                                            } else {
                                                0.04
                                            };
                                        this.render_chart_preview(cx);
                                    }),
                                ))
                            })
                            .child(self.render_chart_toggle_btn(
                                "trans",
                                "Transparent",
                                spec.transparent_bg,
                                cx.listener(|this, _, _, cx| {
                                    this.charts.spec.transparent_bg =
                                        !this.charts.spec.transparent_bg;
                                    this.render_chart_preview(cx);
                                }),
                            )),
                    ),
            )
            // 5. Visual No-Code Data Table
            .child(self.render_chart_data_editor(cx))
            .children(self.charts.status_note.as_ref().map(|note| {
                div()
                    .text_xs()
                    .text_color(cx.theme().primary)
                    .child(note.clone())
            }))
            .into_any_element()
    }

    fn render_chart_toggle_btn(
        &self,
        id: &'static str,
        label: &'static str,
        active: bool,
        on_click: impl Fn(&gpui_kit::gpui::ClickEvent, &mut gpui_kit::gpui::Window, &mut gpui_kit::gpui::App)
            + 'static,
    ) -> AnyElement {
        Button::new(SharedString::from(format!("chart-toggle-{id}")))
            .outline()
            .xsmall()
            .when(active, |b| b.primary())
            .label(label)
            .on_click(on_click)
            .into_any_element()
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_charts_preview_pane(
        &self,
        preview_avail_w: f32,
        preview_avail_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (dir_exists, saved_entries) = self
            .workspace
            .as_ref()
            .map_or((false, Vec::new()), |ws| scan_chart_bundles(ws.root()));
        let saved_count = saved_entries.len();

        let body: AnyElement = match self.charts.right_tab {
            ChartsRightTab::Preview => {
                if let Some(ref err) = self.charts.error {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .child(
                            div()
                                .max_w_full()
                                .p_4()
                                .rounded(cx.theme().radius_lg)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.45))
                                .bg(cx.theme().danger.opacity(0.08))
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(err.clone()),
                        )
                        .into_any_element()
                } else {
                    let zoom = f32::from(self.charts.zoom_pct.clamp(25, 250)) / 100.0;
                    let exp_w = (self.charts.spec.width_px as f32).max(160.0);
                    let exp_h = (self.charts.spec.height_px as f32).max(120.0);
                    let fit_w = (preview_avail_w - 56.0).max(200.0);
                    let fit_h = (preview_avail_h - 96.0).max(160.0);
                    let fit_scale = (fit_w / exp_w).min(fit_h / exp_h).min(1.0);
                    let w = (exp_w * fit_scale * zoom).max(180.0);
                    let h = (exp_h * fit_scale * zoom).max(140.0);
                    let outer_r = (w.min(h) * 0.28).clamp(44.0, 180.0);
                    let native_el = render_native_gpui_chart(
                        "live-preview",
                        &self.charts.spec,
                        true,
                        outer_r,
                        cx,
                    );
                    div()
                        .id("charts-preview-scroll")
                        .size_full()
                        .overflow_scrollbar()
                        .p_4()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().w(px(w)).h(px(h)).flex_shrink_0().overflow_hidden().child(native_el))
                        .into_any_element()
                }
            }
            ChartsRightTab::Saved => {
                if !dir_exists || saved_entries.is_empty() {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_EMPTY_SAVED)))
                        .into_any_element()
                } else {
                    self.render_charts_gallery_view(saved_entries, cx)
                }
            }
        };

        let active_tab_idx = match self.charts.right_tab {
            ChartsRightTab::Preview => 0,
            ChartsRightTab::Saved => 1,
        };
        let zoom_label = SharedString::from(format!("{}%", self.charts.zoom_pct));

        div()
            .size_full()
            .v_flex()
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        TabBar::new("charts-right-tabs")
                            .underline()
                            .selected_index(active_tab_idx)
                            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                this.charts.right_tab = if *idx == 1 {
                                    ChartsRightTab::Saved
                                } else {
                                    ChartsRightTab::Preview
                                };
                                cx.notify();
                            }))
                            .child(Tab::new().label(
                                self.t(&LocalizedMessage::new(keys::IDE_CHARTS_TAB_PREVIEW)),
                            ))
                            .child(
                                Tab::new().label(SharedString::from(format!(
                                    "{} ({saved_count})",
                                    self.t(&LocalizedMessage::new(keys::IDE_CHARTS_TAB_SAVED))
                                ))),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(Tag::secondary().xsmall().child(format!(
                                "{}×{}",
                                self.charts.spec.width_px, self.charts.spec.height_px
                            )))
                            .child(
                                Button::new("charts-zoom-out")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomOut)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.charts.zoom_pct =
                                            this.charts.zoom_pct.saturating_sub(15).max(25);
                                        cx.notify();
                                    })),
                            )
                            .child(Tag::secondary().xsmall().child(zoom_label))
                            .child(
                                Button::new("charts-zoom-in")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomIn)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.charts.zoom_pct = (this.charts.zoom_pct + 15).min(250);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().w_full().child(body))
            .into_any_element()
    }
}
