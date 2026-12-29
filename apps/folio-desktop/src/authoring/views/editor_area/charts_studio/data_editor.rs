use crate::shell::FolioShell;
use folio_authoring::charts::ChartKind;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    px,
};
use gpui_kit::prelude::FluentBuilder as _;

const CUSTOM_COLOR_CHOICES: &[&str] = &[
    "#2563EB", "#059669", "#D97706", "#DC2626", "#7C3AED", "#0891B2", "#DB2777", "#4F46E5",
    "#16A34A", "#EA580C", "#0F172A", "#64748B",
];

impl FolioShell {
    /// Rebuilds the graphical data-table cell inputs from `self.charts.spec`
    /// and binds live `InputEvent::Change` listeners.
    pub(super) fn rebuild_chart_data_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.charts.category_inputs.clear();
        self.charts.series_name_inputs.clear();
        self.charts.series_value_inputs.clear();
        self.charts.candle_inputs.clear();
        self.charts.sankey_inputs.clear();
        self.charts._data_subs.clear();

        let mut subs: Vec<Subscription> = Vec::new();
        match self.charts.spec.kind {
            ChartKind::Candlestick => {
                for (row_idx, candle) in self.charts.spec.candles.iter().enumerate() {
                    let lbl = cx.new(|cx| InputState::new(window, cx).default_value(&candle.label));
                    let open = cx.new(|cx| {
                        InputState::new(window, cx).default_value(candle.open.to_string())
                    });
                    let high = cx.new(|cx| {
                        InputState::new(window, cx).default_value(candle.high.to_string())
                    });
                    let low = cx.new(|cx| {
                        InputState::new(window, cx).default_value(candle.low.to_string())
                    });
                    let close = cx.new(|cx| {
                        InputState::new(window, cx).default_value(candle.close.to_string())
                    });
                    for (field_idx, ent) in [&lbl, &open, &high, &low, &close].into_iter().enumerate()
                    {
                        subs.push(cx.subscribe(ent, move |this, input, ev: &InputEvent, cx| {
                            if !matches!(ev, InputEvent::Change) || this.charts.syncing_inputs {
                                return;
                            }
                            let val = input.read(cx).value().to_string();
                            if let Some(c) = this.charts.spec.candles.get_mut(row_idx) {
                                match field_idx {
                                    0 => c.label = val,
                                    1 => {
                                        if let Ok(n) = val.trim().parse::<f64>() {
                                            c.open = n;
                                        }
                                    }
                                    2 => {
                                        if let Ok(n) = val.trim().parse::<f64>() {
                                            c.high = n;
                                        }
                                    }
                                    3 => {
                                        if let Ok(n) = val.trim().parse::<f64>() {
                                            c.low = n;
                                        }
                                    }
                                    _ => {
                                        if let Ok(n) = val.trim().parse::<f64>() {
                                            c.close = n;
                                        }
                                    }
                                }
                                this.render_chart_preview(cx);
                            }
                        }));
                    }
                    self.charts
                        .candle_inputs
                        .push([lbl, open, high, low, close]);
                }
            }
            ChartKind::Sankey => {
                for (row_idx, link) in self.charts.spec.sankey_links.iter().enumerate() {
                    let src = cx.new(|cx| InputState::new(window, cx).default_value(&link.source));
                    let tgt = cx.new(|cx| InputState::new(window, cx).default_value(&link.target));
                    let val_ent = cx.new(|cx| {
                        InputState::new(window, cx).default_value(link.value.to_string())
                    });
                    for (field_idx, ent) in [&src, &tgt, &val_ent].into_iter().enumerate() {
                        subs.push(cx.subscribe(ent, move |this, input, ev: &InputEvent, cx| {
                            if !matches!(ev, InputEvent::Change) || this.charts.syncing_inputs {
                                return;
                            }
                            let val = input.read(cx).value().to_string();
                            if let Some(l) = this.charts.spec.sankey_links.get_mut(row_idx) {
                                match field_idx {
                                    0 => l.source = val,
                                    1 => l.target = val,
                                    _ => {
                                        if let Ok(n) = val.trim().parse::<f64>() {
                                            l.value = n.max(0.1);
                                        }
                                    }
                                }
                                this.render_chart_preview(cx);
                            }
                        }));
                    }
                    self.charts.sankey_inputs.push([src, tgt, val_ent]);
                }
            }
            _ => {
                for (ci, cat) in self.charts.spec.categories.iter().enumerate() {
                    let cat_ent = cx.new(|cx| InputState::new(window, cx).default_value(cat));
                    subs.push(cx.subscribe(&cat_ent, move |this, input, ev: &InputEvent, cx| {
                        if !matches!(ev, InputEvent::Change) || this.charts.syncing_inputs {
                            return;
                        }
                        let val = input.read(cx).value().to_string();
                        if let Some(slot) = this.charts.spec.categories.get_mut(ci) {
                            *slot = val;
                            this.render_chart_preview(cx);
                        }
                    }));
                    self.charts.category_inputs.push(cat_ent);
                }

                for (si, series) in self.charts.spec.series.iter().enumerate() {
                    let name_ent =
                        cx.new(|cx| InputState::new(window, cx).default_value(&series.name));
                    subs.push(cx.subscribe(&name_ent, move |this, input, ev: &InputEvent, cx| {
                        if !matches!(ev, InputEvent::Change) || this.charts.syncing_inputs {
                            return;
                        }
                        let val = input.read(cx).value().to_string();
                        if let Some(s) = this.charts.spec.series.get_mut(si) {
                            s.name = val;
                            this.render_chart_preview(cx);
                        }
                    }));
                    self.charts.series_name_inputs.push(name_ent);

                    let mut val_row = Vec::new();
                    for ci in 0..self.charts.spec.categories.len() {
                        let initial = series.values.get(ci).copied().unwrap_or(0.0);
                        let cell_ent = cx.new(|cx| {
                            InputState::new(window, cx).default_value(initial.to_string())
                        });
                        subs.push(cx.subscribe(&cell_ent, move |this, input, ev: &InputEvent, cx| {
                            if !matches!(ev, InputEvent::Change) || this.charts.syncing_inputs {
                                return;
                            }
                            let val = input.read(cx).value().to_string();
                            if let Ok(num) = val.trim().parse::<f64>()
                                && let Some(s) = this.charts.spec.series.get_mut(si)
                            {
                                if s.values.len() <= ci {
                                    s.values.resize(ci + 1, 0.0);
                                }
                                s.values[ci] = num;
                                this.render_chart_preview(cx);
                            }
                        }));
                        val_row.push(cell_ent);
                    }
                    self.charts.series_value_inputs.push(val_row);
                }
            }
        }
        self.charts._data_subs = subs;
    }

    pub(super) fn cycle_series_color(&mut self, series_idx: usize, cx: &mut Context<Self>) {
        let mut palette = self.charts.spec.effective_palette();
        while palette.series.len() <= series_idx {
            palette.series.push("#2563EB".to_owned());
        }
        let current = &palette.series[series_idx];
        let next_idx = CUSTOM_COLOR_CHOICES
            .iter()
            .position(|c| c.eq_ignore_ascii_case(current))
            .map_or(0, |i| (i + 1) % CUSTOM_COLOR_CHOICES.len());
        palette.series[series_idx] = CUSTOM_COLOR_CHOICES[next_idx].to_owned();
        self.charts.spec.custom_palette = Some(palette);
        self.render_chart_preview(cx);
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_chart_data_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.charts.spec.kind {
            ChartKind::Candlestick => self.render_candlestick_table(cx),
            ChartKind::Sankey => self.render_sankey_table(cx),
            _ => self.render_series_table(cx),
        }
    }

    #[expect(clippy::too_many_lines)]
    fn render_series_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.charts.spec.effective_palette();
        let can_del_cat = self.charts.spec.categories.len() > 1;
        let can_del_ser = self.charts.spec.series.len() > 1;

        div()
            .w_full()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_DATA_TABLE))),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_1p5()
                            .child(
                                Button::new("chart-add-col")
                                    .outline()
                                    .xsmall()
                                    .label(self.t(&LocalizedMessage::new(
                                        keys::IDE_CHARTS_ADD_CATEGORY,
                                    )))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let next = this.charts.spec.categories.len() + 1;
                                        this.charts.spec.categories.push(format!("C{next}"));
                                        for s in &mut this.charts.spec.series {
                                            s.values.push(25.0);
                                        }
                                        this.rebuild_chart_data_inputs(window, cx);
                                        this.render_chart_preview(cx);
                                    })),
                            )
                            .child(
                                Button::new("chart-add-series")
                                    .outline()
                                    .xsmall()
                                    .label(self.t(&LocalizedMessage::new(
                                        keys::IDE_CHARTS_ADD_SERIES,
                                    )))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let idx = this.charts.spec.series.len() + 1;
                                        let len = this.charts.spec.categories.len();
                                        this.charts.spec.series.push(
                                            folio_authoring::charts::ChartSeries {
                                                name: format!("Series {idx}"),
                                                values: vec![30.0; len],
                                            },
                                        );
                                        this.rebuild_chart_data_inputs(window, cx);
                                        this.render_chart_preview(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary.opacity(0.4))
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(div().w(px(108.0)).text_xs().text_color(cx.theme().muted_foreground).child("Series"))
                            .children(self.charts.category_inputs.iter().enumerate().map(|(ci, cat_ent)| {
                                div()
                                    .flex_1()
                                    .min_w(px(58.0))
                                    .h_flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(div().flex_1().child(Input::new(cat_ent).xsmall()))
                                    .when(can_del_cat, |d| {
                                        d.child(
                                            Button::new(("chart-del-col", ci))
                                                .ghost()
                                                .xsmall()
                                                .icon(Icon::new(LucideIcon::X).xsmall())
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    if this.charts.spec.categories.len() > 1 {
                                                        this.charts.spec.categories.remove(ci);
                                                        for s in &mut this.charts.spec.series {
                                                            if ci < s.values.len() {
                                                                s.values.remove(ci);
                                                            }
                                                        }
                                                        this.rebuild_chart_data_inputs(window, cx);
                                                        this.render_chart_preview(cx);
                                                    }
                                                })),
                                        )
                                    })
                            })),
                    )
                    .children(self.charts.series_name_inputs.iter().enumerate().map(|(si, name_ent)| {
                        let hex = palette
                            .series
                            .get(si)
                            .map_or("#2563EB", String::as_str);
                        let color = parse_hex_color_or_default(hex);
                        let row_vals = &self.charts.series_value_inputs[si];
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .w(px(108.0))
                                    .h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(("chart-series-color", si))
                                            .w(px(16.0))
                                            .h(px(16.0))
                                            .rounded(px(4.0))
                                            .bg(color)
                                            .border_1()
                                            .border_color(cx.theme().border)
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cycle_series_color(si, cx);
                                            })),
                                    )
                                    .child(div().flex_1().child(Input::new(name_ent).xsmall())),
                            )
                            .children(row_vals.iter().map(|cell| {
                                div().flex_1().min_w(px(58.0)).child(Input::new(cell).xsmall())
                            }))
                            .child(
                                Button::new(("chart-del-ser", si))
                                    .ghost()
                                    .xsmall()
                                    .disabled(!can_del_ser)
                                    .icon(Icon::new(LucideIcon::Trash).xsmall())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.charts.spec.series.len() > 1 {
                                            this.charts.spec.series.remove(si);
                                            this.rebuild_chart_data_inputs(window, cx);
                                            this.render_chart_preview(cx);
                                        }
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_candlestick_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_del = self.charts.spec.candles.len() > 1;
        div()
            .w_full()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_DATA_TABLE))),
                    )
                    .child(
                        Button::new("chart-add-candle")
                            .outline()
                            .xsmall()
                            .label(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_ADD_ROW)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                let n = this.charts.spec.candles.len() + 1;
                                this.charts.spec.candles.push(
                                    folio_authoring::charts::ChartCandle {
                                        label: format!("D{n}"),
                                        open: 110.0,
                                        high: 120.0,
                                        low: 105.0,
                                        close: 116.0,
                                    },
                                );
                                this.rebuild_chart_data_inputs(window, cx);
                                this.render_chart_preview(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .gap_1()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(div().w(px(72.0)).child("Label"))
                            .child(div().flex_1().child("Open"))
                            .child(div().flex_1().child("High"))
                            .child(div().flex_1().child("Low"))
                            .child(div().flex_1().child("Close"))
                            .child(div().w(px(24.0))),
                    )
                    .children(self.charts.candle_inputs.iter().enumerate().map(|(i, row)| {
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().w(px(72.0)).child(Input::new(&row[0]).xsmall()))
                            .child(div().flex_1().child(Input::new(&row[1]).xsmall()))
                            .child(div().flex_1().child(Input::new(&row[2]).xsmall()))
                            .child(div().flex_1().child(Input::new(&row[3]).xsmall()))
                            .child(div().flex_1().child(Input::new(&row[4]).xsmall()))
                            .child(
                                Button::new(("chart-del-candle", i))
                                    .ghost()
                                    .xsmall()
                                    .disabled(!can_del)
                                    .icon(Icon::new(LucideIcon::Trash).xsmall())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.charts.spec.candles.len() > 1 {
                                            this.charts.spec.candles.remove(i);
                                            this.rebuild_chart_data_inputs(window, cx);
                                            this.render_chart_preview(cx);
                                        }
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_sankey_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_del = self.charts.spec.sankey_links.len() > 1;
        div()
            .w_full()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_DATA_TABLE))),
                    )
                    .child(
                        Button::new("chart-add-link")
                            .outline()
                            .xsmall()
                            .label(self.t(&LocalizedMessage::new(keys::IDE_CHARTS_ADD_ROW)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.charts.spec.sankey_links.push(
                                    folio_authoring::charts::ChartSankeyLink {
                                        source: "Source".to_owned(),
                                        target: "Target".to_owned(),
                                        value: 20.0,
                                    },
                                );
                                this.rebuild_chart_data_inputs(window, cx);
                                this.render_chart_preview(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .h_flex()
                            .gap_1()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(div().flex_1().child("From"))
                            .child(div().flex_1().child("To"))
                            .child(div().w(px(72.0)).child("Value"))
                            .child(div().w(px(24.0))),
                    )
                    .children(self.charts.sankey_inputs.iter().enumerate().map(|(i, row)| {
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(div().flex_1().child(Input::new(&row[0]).xsmall()))
                            .child(div().flex_1().child(Input::new(&row[1]).xsmall()))
                            .child(div().w(px(72.0)).child(Input::new(&row[2]).xsmall()))
                            .child(
                                Button::new(("chart-del-link", i))
                                    .ghost()
                                    .xsmall()
                                    .disabled(!can_del)
                                    .icon(Icon::new(LucideIcon::Trash).xsmall())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.charts.spec.sankey_links.len() > 1 {
                                            this.charts.spec.sankey_links.remove(i);
                                            this.rebuild_chart_data_inputs(window, cx);
                                            this.render_chart_preview(cx);
                                        }
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }
}

fn parse_hex_color_or_default(hex: &str) -> gpui_kit::gpui::Rgba {
    let trimmed = hex.trim().trim_start_matches('#');
    let val = u32::from_str_radix(trimmed, 16).unwrap_or(0x2563EB);
    gpui_kit::gpui::rgb(val)
}
