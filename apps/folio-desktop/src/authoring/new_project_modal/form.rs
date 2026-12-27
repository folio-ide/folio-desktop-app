use super::{
    DocumentLangCb, NewProjectLabels, NewProjectViewState, ProjectArchCb, ProjectLayoutCb,
    StylePresetCb,
};
use folio_authoring::workspace::{
    DocumentLanguage, ProjectArchitecture, ProjectLayout, StylePreset,
};
use gpui_kit::base::{Selectable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use std::rc::Rc;

#[expect(clippy::too_many_arguments)]
pub(super) fn render_left_form<B, Cr, Cl, G>(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    browse: B,
    select_architecture: ProjectArchCb,
    select_preset: StylePresetCb,
    select_language: DocumentLangCb,
    select_layout: ProjectLayoutCb,
    toggle_git: G,
    create: Cr,
    on_close: Rc<Cl>,
    cx: &App,
) -> impl IntoElement
where
    B: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Cr: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Cl: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    G: Fn(&bool, &mut Window, &mut App) + 'static,
{
    let git_row = div()
        .w_full()
        .h_flex()
        .items_center()
        .justify_between()
        .gap_3()
        .pt_1()
        .child(
            div()
                .v_flex()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(labels.init_git_label.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(labels.git_desc.clone()),
                ),
        )
        .child(
            Switch::new("new-proj-git-switch")
                .checked(state.init_git)
                .on_click(toggle_git),
        );

    let buttons = div()
        .w_full()
        .h_flex()
        .items_center()
        .gap_2()
        .pt_1()
        .child(
            Button::new("new-proj-create")
                .primary()
                .small()
                .label(labels.create_label.clone())
                .on_click(create),
        )
        .child(
            Button::new("new-proj-cancel")
                .ghost()
                .small()
                .label(labels.cancel_label.clone())
                .on_click(move |ev, win, app| on_close(ev, win, app)),
        );

    let title_block = render_left_title(&labels.title, &labels.subtitle, cx);
    let name_loc_section = render_name_and_location_fields(state, labels, browse, cx);

    div()
        .flex_1()
        .min_w(px(340.0))
        .v_flex()
        .gap_4()
        .child(title_block)
        .child(name_loc_section)
        .child(render_format_section(
            state,
            labels,
            select_architecture,
            select_preset,
            cx,
        ))
        .child(render_lang_and_layout(
            state,
            labels,
            select_language,
            select_layout,
            cx,
        ))
        .child(git_row)
        .when_some(state.error, |el, err| {
            el.child(
                div()
                    .w_full()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().danger)
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(err.to_owned()),
            )
        })
        .child(buttons)
}

fn render_left_title(title: &SharedString, subtitle: &SharedString, cx: &App) -> impl IntoElement {
    div()
        .v_flex()
        .gap_1()
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(title.clone()),
                )
                .child(Tag::secondary().xsmall().child("Typst · Pandoc")),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(subtitle.clone()),
        )
}

fn render_name_and_location_fields<B>(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    browse: B,
    cx: &App,
) -> impl IntoElement
where
    B: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let full_preview_path = if state.name_value.trim().is_empty() {
        state.parent_dir.display().to_string()
    } else {
        state
            .parent_dir
            .join(state.name_value.trim())
            .display()
            .to_string()
    };
    div()
        .w_full()
        .v_flex()
        .gap_3()
        .child(
            div()
                .w_full()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(labels.name_label.clone()),
                )
                .child(Input::new(state.name_input).small()),
        )
        .child(
            div()
                .w_full()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(labels.location_label.clone()),
                )
                .child(
                    div()
                        .w_full()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px_2p5()
                                .py_1p5()
                                .rounded(cx.theme().radius)
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().secondary.opacity(0.4))
                                .h_flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::FolderOpen).xsmall())
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .text_color(cx.theme().foreground)
                                        .child(full_preview_path),
                                ),
                        )
                        .child(
                            Button::new("new-proj-browse")
                                .outline()
                                .small()
                                .label(labels.browse_label.clone())
                                .on_click(browse),
                        ),
                ),
        )
}

fn render_format_section(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    select_architecture: ProjectArchCb,
    select_preset: StylePresetCb,
    cx: &App,
) -> impl IntoElement {
    let arch_choices: [(ProjectArchitecture, SharedString, SharedString); 3] = [
        (
            ProjectArchitecture::Hybrid,
            labels.arch_hybrid_title.clone(),
            labels.arch_hybrid_desc.clone(),
        ),
        (
            ProjectArchitecture::Native,
            labels.arch_native_title.clone(),
            labels.arch_native_desc.clone(),
        ),
        (
            ProjectArchitecture::Dual,
            labels.arch_dual_title.clone(),
            labels.arch_dual_desc.clone(),
        ),
    ];
    let on_arch = Rc::new(select_architecture);
    let mut arch_list = div().w_full().v_flex().gap_1p5();
    for (ix, (arch_val, title, desc)) in arch_choices.into_iter().enumerate() {
        let selected = state.architecture == arch_val;
        arch_list = arch_list.child(render_arch_radio_row(
            ix,
            arch_val,
            title,
            desc,
            selected,
            Rc::clone(&on_arch),
            cx,
        ));
    }

    let preset_pills = render_preset_pills(state.style_packs, state.selected_preset_id, select_preset);

    div()
        .w_full()
        .v_flex()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(labels.format_label.clone()),
        )
        .child(arch_list)
        .when(!state.style_packs.is_empty(), |el| {
            el.child(
                div()
                    .pt_1()
                    .v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().muted_foreground)
                            .child(labels.style_pack_label.clone()),
                    )
                    .child(preset_pills),
            )
        })
}

fn render_arch_radio_row(
    ix: usize,
    arch_val: ProjectArchitecture,
    title: SharedString,
    desc: SharedString,
    selected: bool,
    cb: Rc<ProjectArchCb>,
    cx: &App,
) -> impl IntoElement {
    ListItem::new(("new-proj-arch", ix))
        .px_3()
        .py_2()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(if selected {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .selected(selected)
        .on_click(move |_, win, app| cb(arch_val, win, app))
        .child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .gap_2p5()
                .child(
                    div()
                        .size(px(14.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if selected {
                            cx.theme().primary
                        } else {
                            cx.theme().muted_foreground
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(selected, |el| {
                            el.child(div().size(px(8.0)).rounded_full().bg(cx.theme().primary))
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .v_flex()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(cx.theme().foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(desc),
                        ),
                ),
        )
}

fn render_preset_pills(
    style_packs: &[StylePreset],
    selected_preset_id: &str,
    select_preset: StylePresetCb,
) -> impl IntoElement {
    let on_preset = Rc::new(select_preset);
    let mut preset_pills = div().w_full().h_flex().flex_wrap().gap_1p5();
    for (ix, preset) in style_packs.iter().enumerate() {
        let selected = selected_preset_id == preset.id;
        let cb = Rc::clone(&on_preset);
        let pid = preset.id.clone();
        preset_pills = preset_pills.child(
            Button::new(ElementId::Name(format!("new-proj-preset-{ix}").into()))
                .xsmall()
                .outline()
                .selected(selected)
                .label(preset.label.clone())
                .on_click(move |_, win, app| cb(pid.clone(), win, app)),
        );
    }
    preset_pills
}

fn render_lang_and_layout(
    state: &NewProjectViewState<'_>,
    labels: &NewProjectLabels,
    select_language: DocumentLangCb,
    select_layout: ProjectLayoutCb,
    cx: &App,
) -> impl IntoElement {
    let on_lang = Rc::new(select_language);
    let on_layout = Rc::new(select_layout);

    let mut lang_pills = div().h_flex().gap_1();
    for (ix, lang) in DocumentLanguage::ALL.iter().enumerate() {
        let selected = state.language == *lang;
        let cb = Rc::clone(&on_lang);
        let l = *lang;
        lang_pills = lang_pills.child(
            Button::new(("new-proj-lang", ix))
                .xsmall()
                .outline()
                .selected(selected)
                .label(lang.label())
                .on_click(move |_, win, app| cb(l, win, app)),
        );
    }

    let mut layout_cards = div().w_full().h_flex().gap_2();
    for (ix, layout) in ProjectLayout::ALL.iter().enumerate() {
        let selected = state.layout == *layout;
        let lay = *layout;
        let desc = match lay {
            ProjectLayout::Academic => labels.layout_academic_desc.clone(),
            ProjectLayout::Simple => labels.layout_simple_desc.clone(),
        };
        layout_cards = layout_cards.child(render_layout_card(
            ix,
            lay,
            desc,
            selected,
            Rc::clone(&on_layout),
            cx,
        ));
    }

    div()
        .w_full()
        .v_flex()
        .gap_3()
        .child(
            div()
                .v_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(labels.language_label.clone()),
                )
                .child(lang_pills),
        )
        .child(
            div()
                .w_full()
                .v_flex()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(labels.structure_label.clone()),
                )
                .child(layout_cards),
        )
}

fn render_layout_card(
    ix: usize,
    lay: ProjectLayout,
    desc: SharedString,
    selected: bool,
    cb: Rc<ProjectLayoutCb>,
    cx: &App,
) -> impl IntoElement {
    div().flex_1().min_w_0().child(
        ListItem::new(("new-proj-layout", ix))
            .px_2p5()
            .py_1p5()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(if selected {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .selected(selected)
            .on_click(move |_, win, app| cb(lay, win, app))
            .child(
                div()
                    .w_full()
                    .v_flex()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(lay.label()),
                            )
                            .when(selected, |el| {
                                el.child(
                                    Icon::new(IconName::Check)
                                        .xsmall()
                                        .text_color(cx.theme().primary),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(desc),
                    ),
            ),
    )
}
