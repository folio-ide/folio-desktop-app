use super::svg::{compute_fit_zoom_pct, sanitize_diagram_stem};
use folio_authoring::workspace::scan_diagram_bundles;
use super::{DiagramKind, DiagramOutputFormat, DiagramsRightTab};
use crate::shell::FolioShell;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px, relative,
};

impl FolioShell {
    #[expect(clippy::too_many_lines)]
    pub(super) fn render_diagrams_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let title = self.t(&LocalizedMessage::new(keys::IDE_NAV_DIAGRAMS));
        let render_lbl = self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_RENDER));
        let save_lbl = self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_SAVE_ASSET));
        let copy_lbl = self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_COPY_SNIPPET));
        let copy_code_lbl = self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_COPY_CODE));
        let source_code = self.diagrams.source_input.read(cx).value().to_string();

        let engine_idx = DiagramKind::ALL
            .iter()
            .position(|&k| k == self.diagrams.engine)
            .unwrap_or(0);
        let mut engine_tabs = TabBar::new("diagrams-engine-tabs")
            .pill()
            .xsmall()
            .selected_index(engine_idx)
            .on_click(cx.listener(|this, idx: &usize, win, cx| {
                if let Some(&kind) = DiagramKind::ALL.get(*idx) {
                    this.diagrams.engine = kind;
                    this.diagrams.source_input.update(cx, |input, cx| {
                        input.set_value(kind.sample_source(), win, cx);
                    });
                    this.diagrams.error = None;
                    cx.notify();
                }
            }));
        for kind in DiagramKind::ALL {
            engine_tabs = engine_tabs.child(Tab::new().label(kind.label()));
        }

        let fmt_idx = usize::from(self.diagrams.output_format == DiagramOutputFormat::Png);
        let fmt_tabs = TabBar::new("diagrams-format-tabs")
            .pill()
            .xsmall()
            .selected_index(fmt_idx)
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                this.diagrams.output_format = if *idx == 1 {
                    DiagramOutputFormat::Png
                } else {
                    DiagramOutputFormat::Svg
                };
                cx.notify();
            }))
            .child(Tab::new().label(DiagramOutputFormat::Svg.label()))
            .child(Tab::new().label(DiagramOutputFormat::Png.label()));

        let has_preview = self.diagrams.preview_bytes.is_some();
        let has_ws = self.workspace.is_some();
        let stem = sanitize_diagram_stem(self.diagrams.filename_input.read(cx).value().trim());
        let ext = self.diagrams.output_format.slug();
        let snippet = format!("![{stem}](assets/diagrams/{stem}.{ext})");

        div()
            .w_full()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(cx.theme().border)
            .v_flex()
            .gap_2()
            .child(
                div()
                    .w_full()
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
                                Icon::new(LucideIcon::GitFork)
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
                            .child(Tag::secondary().xsmall().child("Rust Native")),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().w(px(140.0)).child(
                                    Input::new(&self.diagrams.filename_input).xsmall(),
                                ),
                            )
                            .child(fmt_tabs)
                            .child(
                                Button::new("diagrams-render-btn")
                                    .primary()
                                    .xsmall()
                                    .disabled(self.diagrams.rendering)
                                    .icon(LucideIcon::Play)
                                    .label(render_lbl)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.render_diagram(cx);
                                    })),
                            )
                            .child(
                                Button::new("diagrams-save-btn")
                                    .outline()
                                    .xsmall()
                                    .disabled(!has_preview || !has_ws)
                                    .icon(LucideIcon::Download)
                                    .label(save_lbl)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_diagram_to_assets(cx);
                                    })),
                            )
                            .child(
                                Button::new("diagrams-copy-code-btn")
                                    .outline()
                                    .xsmall()
                                    .disabled(source_code.trim().is_empty())
                                    .icon(LucideIcon::Code)
                                    .label(copy_code_lbl)
                                    .on_click(move |_, _, app| {
                                        app.write_to_clipboard(ClipboardItem::new_string(
                                            source_code.clone(),
                                        ));
                                    }),
                            )
                            .child(
                                Button::new("diagrams-copy-snippet-btn")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::Copy)
                                    .tooltip(copy_lbl)
                                    .on_click(move |_, _, app| {
                                        app.write_to_clipboard(ClipboardItem::new_string(
                                            snippet.clone(),
                                        ));
                                    }),
                            )
                            .child(
                                Button::new("diagrams-open-drawio-btn")
                                    .outline()
                                    .xsmall()
                                    .icon(LucideIcon::ExternalLink)
                                    .label("draw.io")
                                    .tooltip(self.t(&LocalizedMessage::new(
                                        keys::IDE_DIAGRAMS_DRAWIO_TIP,
                                    )))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_drawio_action(None, cx);
                                    })),
                            ),
                    ),
            )
            .child(engine_tabs)
    }

    pub(super) fn render_diagrams_editor_pane(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut editor = Editor::new(&self.diagrams.source_input)
            .bordered(false)
            .h(relative(1.0))
            .text_size(px(f32::from(self.config.editor.font_size_px)));
        if let Some(ref family) = self.config.editor.font_family {
            editor = editor.font_family(family.clone());
        }

        div()
            .size_full()
            .bg(cx.theme().background)
            .p_2()
            .child(editor)
    }

    #[expect(clippy::too_many_lines)]
    pub(super) fn render_diagrams_preview_pane(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (dir_exists, saved_files) = self
            .workspace
            .as_ref()
            .map_or((false, Vec::new()), |ws| scan_diagram_bundles(ws.root()));
        let saved_count = saved_files.len();

        let (active_zoom_pct, has_zoom_target) = match self.diagrams.right_tab {
            DiagramsRightTab::Preview => (
                self.diagrams.zoom_pct.clamp(25, 300),
                self.diagrams.preview_path.is_some(),
            ),
            DiagramsRightTab::Saved => (
                self.diagrams.saved_zoom_pct.clamp(25, 300),
                self.diagrams.saved_preview_path.is_some(),
            ),
        };

        let body: AnyElement = match self.diagrams.right_tab {
            DiagramsRightTab::Preview => {
                if self.diagrams.rendering {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(Spinner::new().small().color(cx.theme().primary))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_RENDERING))),
                        )
                        .into_any_element()
                } else if let Some(ref err) = self.diagrams.error {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .child(
                            div()
                                .max_w(px(480.0))
                                .p_4()
                                .rounded(cx.theme().radius_lg)
                                .border_1()
                                .border_color(cx.theme().danger.opacity(0.45))
                                .bg(cx.theme().danger.opacity(0.08))
                                .text_xs()
                                .text_color(cx.theme().danger)
                                .child(SharedString::from(err.clone())),
                        )
                        .into_any_element()
                } else if let Some(ref path) = self.diagrams.preview_path {
                    Self::render_zoomable_diagram_canvas(
                        "diagrams-preview-scroll",
                        path,
                        self.diagrams.preview_dims,
                        active_zoom_pct,
                        cx,
                    )
                } else {
                    self.render_diagrams_empty_card(dir_exists, cx)
                }
            }
            DiagramsRightTab::Saved => {
                if let Some(ref saved_path) = self.diagrams.saved_preview_path {
                    let saved_name = saved_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("diagram")
                        .to_owned();
                    div()
                        .size_full()
                        .v_flex()
                        .child(
                            div()
                                .w_full()
                                .h(px(34.0))
                                .flex_shrink_0()
                                .px_3()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .bg(cx.theme().background)
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    Button::new("diagrams-saved-back-btn")
                                        .ghost()
                                        .xsmall()
                                        .icon(LucideIcon::ArrowLeft)
                                        .label(saved_name)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.diagrams.saved_preview_path = None;
                                            this.diagrams.saved_preview_dims = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("diagrams-saved-drawio-btn")
                                        .outline()
                                        .xsmall()
                                        .icon(LucideIcon::ExternalLink)
                                        .label("draw.io")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let path = this.diagrams.saved_preview_path.clone();
                                            this.open_drawio_action(path, cx);
                                        })),
                                ),
                        )
                        .child(
                            div().flex_1().min_h_0().w_full().child(
                                Self::render_zoomable_diagram_canvas(
                                    "diagrams-saved-scroll",
                                    saved_path,
                                    self.diagrams.saved_preview_dims,
                                    active_zoom_pct,
                                    cx,
                                ),
                            ),
                        )
                        .into_any_element()
                } else if saved_files.is_empty() {
                    self.render_diagrams_empty_card(dir_exists, cx)
                } else {
                    Self::render_diagrams_gallery_view(saved_files, cx)
                }
            }
        };

        let preview_tab_lbl = self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_TAB_PREVIEW));
        let saved_tab_lbl = format!(
            "{} ({saved_count})",
            self.t(&LocalizedMessage::new(keys::IDE_DIAGRAMS_TAB_SAVED))
        );
        let right_tab_idx = usize::from(self.diagrams.right_tab == DiagramsRightTab::Saved);
        let right_tabs = TabBar::new("diagrams-right-tabs")
            .pill()
            .xsmall()
            .selected_index(right_tab_idx)
            .on_click(cx.listener(|this, idx: &usize, _, cx| {
                this.diagrams.right_tab = if *idx == 1 {
                    DiagramsRightTab::Saved
                } else {
                    DiagramsRightTab::Preview
                };
                cx.notify();
            }))
            .child(Tab::new().label(preview_tab_lbl))
            .child(Tab::new().label(saved_tab_lbl));

        div()
            .size_full()
            .bg(cx.theme().muted)
            .v_flex()
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(right_tabs)
                            .children(self.diagrams.status_note.as_ref().map(|note| {
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_1()
                                    .min_w_0()
                                    .child(
                                        Icon::new(LucideIcon::Check)
                                            .xsmall()
                                            .text_color(cx.theme().success),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().foreground)
                                            .truncate()
                                            .child(SharedString::from(note.clone())),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .flex_shrink_0()
                            .child(
                                Button::new("diagrams-zoom-out")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_zoom_target || active_zoom_pct <= 25)
                                    .icon(LucideIcon::Minus)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match this.diagrams.right_tab {
                                            DiagramsRightTab::Preview => {
                                                this.diagrams.zoom_pct =
                                                    this.diagrams.zoom_pct.saturating_sub(15).max(25);
                                            }
                                            DiagramsRightTab::Saved => {
                                                this.diagrams.saved_zoom_pct = this
                                                    .diagrams
                                                    .saved_zoom_pct
                                                    .saturating_sub(15)
                                                    .max(25);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("diagrams-zoom-reset")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_zoom_target)
                                    .label(format!("{active_zoom_pct}%"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match this.diagrams.right_tab {
                                            DiagramsRightTab::Preview => {
                                                this.diagrams.zoom_pct = 100;
                                            }
                                            DiagramsRightTab::Saved => {
                                                this.diagrams.saved_zoom_pct = 100;
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("diagrams-zoom-in")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_zoom_target || active_zoom_pct >= 300)
                                    .icon(LucideIcon::Plus)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match this.diagrams.right_tab {
                                            DiagramsRightTab::Preview => {
                                                this.diagrams.zoom_pct =
                                                    (this.diagrams.zoom_pct + 15).min(300);
                                            }
                                            DiagramsRightTab::Saved => {
                                                this.diagrams.saved_zoom_pct =
                                                    (this.diagrams.saved_zoom_pct + 15).min(300);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("diagrams-zoom-fit")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!has_zoom_target)
                                    .icon(LucideIcon::Maximize2)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match this.diagrams.right_tab {
                                            DiagramsRightTab::Preview => {
                                                this.diagrams.zoom_pct = compute_fit_zoom_pct(
                                                    this.diagrams.preview_dims,
                                                    720.0,
                                                    560.0,
                                                );
                                            }
                                            DiagramsRightTab::Saved => {
                                                this.diagrams.saved_zoom_pct = compute_fit_zoom_pct(
                                                    this.diagrams.saved_preview_dims,
                                                    720.0,
                                                    560.0,
                                                );
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().w_full().child(body))
    }
}
