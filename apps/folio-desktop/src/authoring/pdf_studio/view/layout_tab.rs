//! Spacious, card-based Style Studio `Page Layout` workspace with visual presets,
//! live font specimen preview, and large color swatch cards.

use std::rc::Rc;

use folio_authoring::typst::{MarginPreset, PageOrientation, PaperSize};
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, rgb,
};

use super::super::layout_section::{layout_choice_row, layout_toggle_row};
use super::super::model::{
    PdfActionCb, PdfClickCb, PdfColorTarget, PdfLayoutSection, PdfStudioLabels, PdfStudioState,
    PdfToggleCb,
};

struct PresetCardSpec {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    accent_hex: u32,
    margin_pad: f32,
    two_col: bool,
}

const PRESET_CARDS: [PresetCardSpec; 4] = [
    PresetCardSpec {
        id: "academic",
        title: "Academic",
        subtitle: "Wide margins · Classic",
        accent_hex: 0x1e3a8a,
        margin_pad: 8.0,
        two_col: false,
    },
    PresetCardSpec {
        id: "book",
        title: "Book",
        subtitle: "Editorial · Balanced",
        accent_hex: 0x7c2d12,
        margin_pad: 9.0,
        two_col: false,
    },
    PresetCardSpec {
        id: "report",
        title: "Report",
        subtitle: "Modern · Structured",
        accent_hex: 0x0f766e,
        margin_pad: 6.0,
        two_col: true,
    },
    PresetCardSpec {
        id: "minimal",
        title: "Minimal",
        subtitle: "Clean · Airy",
        accent_hex: 0x334155,
        margin_pad: 7.0,
        two_col: false,
    },
];

fn parse_hex_rgb(hex: &str, fallback: u32) -> u32 {
    let clean = hex.trim().trim_start_matches('#');
    u32::from_str_radix(clean, 16).unwrap_or(fallback)
}

fn render_preset_card(
    spec: &PresetCardSpec,
    on_apply: Rc<PdfActionCb<&'static str>>,
    cx: &App,
) -> AnyElement {
    let id = spec.id;
    let accent = rgb(spec.accent_hex);
    let line_color = cx.theme().muted_foreground.opacity(0.32);

    let mini_page = div()
        .w_full()
        .h(px(62.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .p(px(spec.margin_pad))
        .v_flex()
        .gap_1()
        .overflow_hidden()
        .child(div().w(px(28.0)).h(px(4.0)).rounded(px(2.0)).bg(accent))
        .child(div().w_full().h(px(2.5)).rounded(px(1.5)).bg(line_color))
        .child(div().w_4_5().h(px(2.5)).rounded(px(1.5)).bg(line_color))
        .child(
            div()
                .flex_1()
                .w_full()
                .h_flex()
                .gap_1()
                .pt_0p5()
                .child(
                    div()
                        .flex_1()
                        .v_flex()
                        .gap_1()
                        .child(div().w_full().h(px(2.0)).rounded(px(1.0)).bg(line_color))
                        .child(div().w_3_5().h(px(2.0)).rounded(px(1.0)).bg(line_color)),
                )
                .children(spec.two_col.then(|| {
                    div()
                        .flex_1()
                        .v_flex()
                        .gap_1()
                        .child(div().w_full().h(px(2.0)).rounded(px(1.0)).bg(line_color))
                        .child(div().w_4_5().h(px(2.0)).rounded(px(1.0)).bg(line_color))
                })),
        );

    div()
        .id(ElementId::Name(format!("pdf-preset-{id}").into()))
        .flex_1()
        .min_w(px(124.0))
        .v_flex()
        .gap_2()
        .p_2p5()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary.opacity(0.35))
        .cursor_pointer()
        .hover(|s| s.border_color(cx.theme().primary).bg(cx.theme().secondary))
        .on_click(move |_, win, app| on_apply(id, win, app))
        .child(mini_page)
        .child(
            div()
                .v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(spec.title),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(cx.theme().muted_foreground)
                        .truncate()
                        .child(spec.subtitle),
                ),
        )
        .into_any_element()
}

fn render_card(title: SharedString, body: AnyElement, cx: &App) -> AnyElement {
    div()
        .w_full()
        .v_flex()
        .gap_2p5()
        .p_3p5()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary.opacity(0.22))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .child(body)
        .into_any_element()
}

fn render_swatch_card(
    id: &'static str,
    label: SharedString,
    hex: &str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let color = rgb(parse_hex_rgb(hex, 0x1e3a8a));
    div()
        .id(id)
        .flex_1()
        .min_w(px(170.0))
        .h_flex()
        .items_center()
        .gap_3()
        .p_3()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(if active {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .bg(cx.theme().background)
        .cursor_pointer()
        .hover(|s| s.bg(cx.theme().secondary))
        .on_click(on_click)
        .child(
            div()
                .w(px(36.0))
                .h(px(36.0))
                .flex_shrink_0()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(color),
        )
        .child(
            div()
                .v_flex()
                .gap_0p5()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(SharedString::from(hex.to_ascii_uppercase())),
                ),
        )
        .into_any_element()
}

#[expect(clippy::too_many_lines, clippy::too_many_arguments)]
pub(super) fn render_pdf_layout_tab<V: 'static>(
    state: &PdfStudioState,
    labels: &PdfStudioLabels,
    _has_typst_files: bool,
    on_cycle_paper: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_orientation: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_margin: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_font_picker: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_cycle_font_size: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_toggle_page_break: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_toggle_page_numbers: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_toggle_toc: impl Fn(&bool, &mut Window, &mut App) + 'static,
    _toggle_section: PdfActionCb<PdfLayoutSection>,
    open_color_picker: PdfActionCb<PdfColorTarget>,
    apply_preset: PdfActionCb<&'static str>,
    toggle_header: PdfToggleCb,
    cycle_leading: PdfClickCb,
    toggle_justify: PdfToggleCb,
    cx: &Context<V>,
) -> AnyElement {
    let paper_value = match state.config.paper {
        PaperSize::A4 => "A4",
        PaperSize::Letter => "Letter",
        PaperSize::Legal => "Legal",
    };
    let orientation_value = match state.config.orientation {
        PageOrientation::Portrait => "Portrait",
        PageOrientation::Landscape => "Landscape",
    };
    let margin_value = match state.config.margin {
        MarginPreset::Normal => "2.2 cm",
        MarginPreset::Narrow => "1.4 cm",
        MarginPreset::Wide => "3.0 cm",
    };
    let font_size_pt = f32::from(state.config.font_size_tenths) / 10.0;
    let font_size_value = format!("{font_size_pt:.1} pt");
    let leading_value = format!(
        "{:.2} em",
        f32::from(state.config.leading_hundredths) / 100.0
    );

    let on_open_color = Rc::new(open_color_picker);
    let on_preset = Rc::new(apply_preset);
    let on_font_click = Rc::new(on_open_font_picker);

    // 1. Visual Quick Presets grid
    let presets_grid = div()
        .w_full()
        .h_flex()
        .flex_wrap()
        .gap_2p5()
        .children(
            PRESET_CARDS
                .iter()
                .map(|spec| render_preset_card(spec, Rc::clone(&on_preset), cx)),
        );
    let presets_section = render_card(SharedString::from("Quick Presets"), presets_grid.into_any_element(), cx);

    let mut root = div().w_full().v_flex().gap_4().child(presets_section);

    // 2. Page: Dimensions & Structure side-by-side responsive cards
    if state.style_caps.has_page {
        let dims_col = div()
            .flex_1()
            .min_w(px(230.0))
            .v_flex()
            .gap_1()
            .p_3()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(layout_choice_row(
                "pdf-engine",
                labels.engine_label.clone(),
                "Typst (.typ)".into(),
                |_, _, _| {},
                cx,
            ))
            .child(layout_choice_row(
                "pdf-paper",
                labels.paper_label.clone(),
                paper_value.into(),
                on_cycle_paper,
                cx,
            ))
            .child(layout_choice_row(
                "pdf-orientation",
                labels.orientation_label.clone(),
                orientation_value.into(),
                on_cycle_orientation,
                cx,
            ))
            .child(layout_choice_row(
                "pdf-margin",
                labels.margins_label.clone(),
                margin_value.into(),
                on_cycle_margin,
                cx,
            ));

        let structure_col = div()
            .flex_1()
            .min_w(px(230.0))
            .v_flex()
            .gap_1()
            .p_3()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(layout_toggle_row(
                "pdf-page-break",
                labels.page_break_label.clone(),
                state.config.page_break_between_files,
                on_toggle_page_break,
                cx,
            ))
            .child(layout_toggle_row(
                "pdf-page-numbers",
                labels.page_numbers_label.clone(),
                state.config.show_page_numbers,
                on_toggle_page_numbers,
                cx,
            ))
            .child(layout_toggle_row(
                "pdf-toc",
                labels.toc_label.clone(),
                state.config.include_toc,
                on_toggle_toc,
                cx,
            ))
            .child(layout_toggle_row(
                "pdf-header",
                labels.header_label.clone(),
                state.config.show_header,
                toggle_header,
                cx,
            ));

        let page_grid = div().w_full().h_flex().flex_wrap().gap_3().child(dims_col).child(structure_col);
        root = root.child(render_card(labels.section_page.clone(), page_grid.into_any_element(), cx));
    }

    // 3. Typography with live font specimen preview
    if state.style_caps.has_text || state.style_caps.has_par {
        let font_family_display = labels.font_family_value.clone();
        let specimen_family = font_family_display.clone();
        let font_cb_specimen = Rc::clone(&on_font_click);
        let font_cb_row = Rc::clone(&on_font_click);

        let specimen = div()
            .id("style-font-specimen")
            .w_full()
            .p_3p5()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .cursor_pointer()
            .hover(|s| s.border_color(cx.theme().primary))
            .on_click(move |ev, win, app| font_cb_specimen(ev, win, app))
            .v_flex()
            .gap_1p5()
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .font_family(specimen_family.clone())
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child("Aa Bb Cc — Typography"),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(cx.theme().radius)
                            .bg(cx.theme().secondary)
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{font_size_value} · {leading_value}")),
                    ),
            )
            .child(
                div()
                    .font_family(specimen_family)
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("The quick brown fox jumps over the lazy dog. 0123456789 — ÁÉÍÓÚ ñ"),
            );

        let mut controls = div().w_full().h_flex().flex_wrap().gap_3();
        if state.style_caps.has_text {
            let text_col = div()
                .flex_1()
                .min_w(px(230.0))
                .v_flex()
                .gap_1()
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(layout_choice_row(
                    "pdf-font-family",
                    labels.font_family_label.clone(),
                    font_family_display,
                    move |ev, win, app| font_cb_row(ev, win, app),
                    cx,
                ))
                .child(layout_choice_row(
                    "pdf-font-size",
                    labels.font_size_label.clone(),
                    font_size_value.into(),
                    on_cycle_font_size,
                    cx,
                ));
            controls = controls.child(text_col);
        }
        if state.style_caps.has_par {
            let par_col = div()
                .flex_1()
                .min_w(px(230.0))
                .v_flex()
                .gap_1()
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(layout_choice_row(
                    "pdf-leading",
                    labels.leading_label.clone(),
                    leading_value.into(),
                    cycle_leading,
                    cx,
                ))
                .child(layout_toggle_row(
                    "pdf-justify",
                    labels.justify_label.clone(),
                    state.config.justify,
                    toggle_justify,
                    cx,
                ));
            controls = controls.child(par_col);
        }

        let typo_body = div().w_full().v_flex().gap_2p5().child(specimen).child(controls);
        root = root.child(render_card(
            labels.section_typography.clone(),
            typo_body.into_any_element(),
            cx,
        ));
    }

    // 4. Colors: primary swatch cards + all dynamically discovered `#let color = rgb(...)` tokens
    if state.style_caps.has_theme || !state.style_ast.color_tokens.is_empty() {
        let mut colors_grid = div().w_full().h_flex().flex_wrap().gap_3();
        if state.style_caps.has_theme {
            colors_grid = colors_grid
                .child(render_swatch_card(
                    "pdf-color-accent",
                    labels.accent_color_label.clone(),
                    &state.config.accent_color,
                    state.color_picker_target == Some(PdfColorTarget::Accent),
                    {
                        let cb = Rc::clone(&on_open_color);
                        move |_, win, app| cb(PdfColorTarget::Accent, win, app)
                    },
                    cx,
                ))
                .child(render_swatch_card(
                    "pdf-color-text",
                    labels.text_color_label.clone(),
                    &state.config.text_color,
                    state.color_picker_target == Some(PdfColorTarget::Text),
                    {
                        let cb = Rc::clone(&on_open_color);
                        move |_, win, app| cb(PdfColorTarget::Text, win, app)
                    },
                    cx,
                ));
        }

        for (idx, token) in state.style_ast.color_tokens.iter().enumerate() {
            let color = rgb(parse_hex_rgb(&token.hex, 0x334155));
            colors_grid = colors_grid.child(
                div()
                    .id(ElementId::Name(format!("style-ast-color-{idx}").into()))
                    .flex_1()
                    .min_w(px(160.0))
                    .h_flex()
                    .items_center()
                    .gap_2p5()
                    .p_2p5()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .child(
                        div()
                            .w(px(28.0))
                            .h(px(28.0))
                            .flex_shrink_0()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(color),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_0p5()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(SharedString::from(token.label.clone())),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(cx.theme().muted_foreground)
                                    .truncate()
                                    .child(SharedString::from(format!(
                                        "{} · {}",
                                        token.name, token.hex
                                    ))),
                            ),
                    ),
            );
        }

        root = root.child(render_card(
            labels.section_colors.clone(),
            colors_grid.into_any_element(),
            cx,
        ));
    }

    // 5. Discovered template rules & blocks (project-agnostic, parsed via `typst-syntax`)
    if !state.style_ast.set_rules.is_empty() || !state.style_ast.blocks.is_empty() {
        let mut overview = div().w_full().v_flex().gap_2p5();

        if !state.style_ast.set_rules.is_empty() {
            let mut rules_wrap = div().w_full().h_flex().flex_wrap().gap_1p5();
            for rule in &state.style_ast.set_rules {
                let heading = match &rule.show_selector {
                    Some(sel) => format!("show {sel}: set {}", rule.target),
                    None => format!("set {}", rule.target),
                };
                let args_preview = rule
                    .args
                    .iter()
                    .map(|a| format!("{}: {}", a.name, a.value))
                    .collect::<Vec<_>>()
                    .join(", ");
                rules_wrap = rules_wrap.child(
                    div()
                        .v_flex()
                        .gap_0p5()
                        .px_2p5()
                        .py_1p5()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(cx.theme().foreground)
                                .child(SharedString::from(heading)),
                        )
                        .children((!args_preview.is_empty()).then(|| {
                            div()
                                .text_size(px(10.0))
                                .text_color(cx.theme().muted_foreground)
                                .child(SharedString::from(args_preview))
                        })),
                );
            }
            overview = overview.child(rules_wrap);
        }

        if !state.style_ast.blocks.is_empty() {
            let mut blocks_wrap = div().w_full().h_flex().flex_wrap().gap_1p5();
            for block in &state.style_ast.blocks {
                blocks_wrap = blocks_wrap.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().secondary.opacity(0.6))
                        .text_xs()
                        .text_color(cx.theme().foreground)
                        .child(SharedString::from(format!("#{}()", block.name))),
                );
            }
            overview = overview.child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child("Template blocks"),
                    )
                    .child(blocks_wrap),
            );
        }

        root = root.child(render_card(
            SharedString::from("Discovered template rules"),
            overview.into_any_element(),
            cx,
        ));
    }

    root.into_any_element()
}
