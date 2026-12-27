//! Presentation views for the Authoring bounded context.

mod editor_toolbar;
mod tab_bar;

use self::editor_toolbar::{render_editor_slash_popover, render_editor_subbar};

use crate::authoring::pane_tree::{DropPlacement, PaneNode, PaneTab, SplitAxis};
use crate::authoring::preview::{PreviewContent, render_preview_pane};
use crate::authoring::DraggedTab;
use crate::shell::FolioShell;
use folio_kernel::DocumentId;
use folio_settings::i18n::LocalizedMessage;
use folio_settings::i18n::locales::keys;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Editor;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::gpui::{
    Bounds, Context, DragMoveEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    ParentElement as _, Pixels, Point, ScrollDelta, ScrollEvent, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, px,
    relative,
};
use std::path::Path;

impl FolioShell {
    pub(crate) fn render_empty_canvas(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.t(&LocalizedMessage::new(keys::SHELL_EMPTY_TITLE));
        let description = self.t(&LocalizedMessage::new(keys::SHELL_EMPTY_DESCRIPTION));
        let open_label = self.t(&LocalizedMessage::new(keys::SHELL_ACTION_OPEN_FOLDER));
        let new_project_label = self.t(&LocalizedMessage::new(keys::PROJECT_NEW_TITLE));

        div()
            .size_full()
            .v_flex()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .px_8()
            .child(
                div()
                    .v_flex()
                    .items_center()
                    .max_w(px(440.0))
                    .gap_4()
                    .child(
                        Icon::new(IconName::FolderOpen)
                            .large()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .v_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_center()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(description),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("shell-new-project")
                                    .primary()
                                    .icon(IconName::Plus)
                                    .label(new_project_label)
                                    .on_click(cx.listener(Self::open_new_project_modal)),
                            )
                            .child(
                                Button::new("shell-open-folder")
                                    .outline()
                                    .icon(IconName::FolderOpen)
                                    .label(open_label)
                                    .on_click(cx.listener(Self::prompt_open_folder)),
                            ),
                    ),
            )
    }

    pub(crate) fn compute_drop_placement(bounds: Bounds<Pixels>, position: Point<Pixels>) -> DropPlacement {
        const DROP_TARGET_SIZE: f32 = 0.2;
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        if width <= 0.0 || height <= 0.0 {
            return DropPlacement::Center;
        }
        let edge_size = width.min(height) * DROP_TARGET_SIZE;
        let rel_x = f32::from(position.x - bounds.left());
        let rel_y = f32::from(position.y - bounds.top());

        if rel_x < edge_size
            || rel_x > width - edge_size
            || rel_y < edge_size
            || rel_y > height - edge_size
        {
            let candidates = [
                (DropPlacement::Left, rel_x),
                (DropPlacement::Right, width - rel_x),
                (DropPlacement::Top, rel_y),
                (DropPlacement::Bottom, height - rel_y),
            ];
            candidates
                .into_iter()
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(DropPlacement::Center, |(placement, _)| placement)
        } else {
            DropPlacement::Center
        }
    }

    pub(crate) fn render_image_viewer_pane(
        &self,
        doc_id: &DocumentId,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let rel_path = doc_id.as_str().to_owned();
        let full_path = self
            .workspace
            .as_ref()
            .map(|ws| ws.root().join(doc_id.as_str()));

        let size_label = full_path
            .as_ref()
            .and_then(|path| std::fs::metadata(path).ok())
            .map(|meta| {
                let bytes = meta.len();
                if bytes >= 1024 * 1024 {
                    #[expect(clippy::cast_precision_loss)]
                    let mb = bytes as f64 / (1024.0 * 1024.0);
                    format!("{mb:.1} MB")
                } else if bytes >= 1024 {
                    format!("{} KB", bytes / 1024)
                } else {
                    format!("{bytes} B")
                }
            });

        let meta_text: SharedString = match size_label {
            Some(sz) => format!("{rel_path}  ·  {sz}").into(),
            None => rel_path.into(),
        };

        let zoom = self.image_viewer_zoom.clamp(0.2, 6.0);
        let pan = self.image_viewer_pan;
        let zoom_pct = (zoom * 100.0).round() as i32;
        let base_w = 720.0 * zoom;
        let base_h = 520.0 * zoom;

        div()
            .id("image-viewer-pane")
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(meta_text),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("img-pane-zoom-out")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomOut)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom =
                                            (this.image_viewer_zoom / 1.25).clamp(0.2, 6.0);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("img-pane-zoom-reset")
                                    .ghost()
                                    .xsmall()
                                    .label(format!("{zoom_pct}%"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom = 1.0;
                                        this.image_viewer_pan = Point::default();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("img-pane-zoom-in")
                                    .ghost()
                                    .xsmall()
                                    .icon(LucideIcon::ZoomIn)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.image_viewer_zoom =
                                            (this.image_viewer_zoom * 1.25).clamp(0.2, 6.0);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("image-viewer-canvas")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_grab()
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                        if ev.modifiers.control {
                            let dy = match ev.delta {
                                ScrollDelta::Pixels(p) => f32::from(p.y),
                                ScrollDelta::Lines(l) => l.y * 24.0,
                            };
                            let factor = if dy > 0.0 { 1.15 } else { 1.0 / 1.15 };
                            this.image_viewer_zoom =
                                (this.image_viewer_zoom * factor).clamp(0.2, 6.0);
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.image_viewer_dragging = true;
                            this.image_viewer_drag_start = Point::new(
                                ev.position.x - this.image_viewer_pan.x,
                                ev.position.y - this.image_viewer_pan.y,
                            );
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        if this.image_viewer_dragging {
                            this.image_viewer_pan = Point::new(
                                ev.position.x - this.image_viewer_drag_start.x,
                                ev.position.y - this.image_viewer_drag_start.y,
                            );
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| {
                            this.image_viewer_dragging = false;
                            cx.notify();
                        }),
                    )
                    .children(full_path.map(|path| {
                        div()
                            .relative()
                            .left(pan.x)
                            .top(pan.y)
                            .flex_none()
                            .child(
                                img(path)
                                    .w(px(base_w))
                                    .h(px(base_h))
                                    .object_fit(ObjectFit::Contain)
                                    .rounded(cx.theme().radius),
                            )
                    })),
            )
    }

    pub(crate) fn render_drop_target_overlay(
        placement: DropPlacement,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let base = div()
            .absolute()
            .bg(cx.theme().tokens.drop_target)
            .border_2()
            .border_color(cx.theme().drag_border)
            .rounded(cx.theme().radius);

        match placement {
            DropPlacement::Left => base.top_0().left_0().w(relative(0.5)).h_full(),
            DropPlacement::Right => base.top_0().right_0().w(relative(0.5)).h_full(),
            DropPlacement::Top => base.top_0().left_0().w_full().h(relative(0.5)),
            DropPlacement::Bottom => base.bottom_0().left_0().w_full().h(relative(0.5)),
            DropPlacement::Center => base.top_0().left_0().size_full(),
        }
    }

    fn render_edit_prediction_card(
        &self,
        doc_id: &DocumentId,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let suggestion = self
            .edit_prediction_suggestion
            .as_ref()
            .filter(|s| s.file_path == doc_id.as_str());
        if !self.edit_prediction_loading && suggestion.is_none() {
            return None;
        }
        let body = if let Some(sug) = suggestion {
            let preview: String = sug.text.lines().take(6).collect::<Vec<_>>().join("\n");
            div()
                .w_full()
                .max_h(px(120.0))
                .overflow_hidden()
                .px_2()
                .py_1p5()
                .rounded(cx.theme().radius)
                .bg(cx.theme().muted)
                .text_xs()
                .text_color(cx.theme().foreground)
                .child(SharedString::from(preview))
                .into_any_element()
        } else {
            div()
                .h_flex()
                .items_center()
                .gap_1p5()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().xsmall().color(cx.theme().primary))
                .child("Predicting next edit…")
                .into_any_element()
        };

        let mut card = div()
            .id("edit-prediction-card")
            .occlude()
            .absolute()
            .bottom_3()
            .right_4()
            .w(px(360.0))
            .max_w(px(460.0))
            .p_2p5()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .shadow_lg()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(cx.theme().foreground)
                            .child(
                                Icon::new(LucideIcon::Sparkles)
                                    .size_3p5()
                                    .text_color(cx.theme().primary),
                            )
                            .child("Edit Prediction"),
                    )
                    .children(suggestion.map(|_| {
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("edit-pred-accept")
                                    .primary()
                                    .xsmall()
                                    .label("Tab · Accept")
                                    .on_click(cx.listener(|this, _, win, cx| {
                                        this.accept_edit_prediction(win, cx);
                                    })),
                            )
                            .child(
                                Button::new("edit-pred-dismiss")
                                    .ghost()
                                    .xsmall()
                                    .label("Esc")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dismiss_edit_prediction(cx);
                                    })),
                            )
                    })),
            )
            .child(body);
        if let Some(ref font) = self.config.editor.font_family {
            card = card.font_family(font.clone());
        }
        Some(card.into_any_element())
    }

    #[expect(clippy::too_many_lines)]
    pub(crate) fn render_pane_node(
        &self,
        node: &PaneNode,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        match node {
            PaneNode::Split { id, axis, children } => {
                let split_id =
                    ElementId::Name(format!("pane-split-{}-{}", id.0, children.len()).into());
                match axis {
                    SplitAxis::Horizontal => {
                        let mut group = h_resizable(split_id);
                        for child in children {
                            group = group.child(
                                resizable_panel().child(self.render_pane_node(child, window, cx)),
                            );
                        }
                        group.into_any_element()
                    }
                    SplitAxis::Vertical => {
                        let mut group = v_resizable(split_id);
                        for child in children {
                            group = group.child(
                                resizable_panel().child(self.render_pane_node(child, window, cx)),
                            );
                        }
                        group.into_any_element()
                    }
                }
            }
            PaneNode::Leaf { id, tabs, active } => {
                let pane_id = *id;
                let is_focused = self.pane_tree.focused() == Some(pane_id);
                let has_drag = cx.has_active_drag();

                let body = match active {
                    Some(PaneTab::Document(doc_id)) => {
                        if let Some(pe) = self.pane_editors.get(&pane_id) {
                            let mut editor_el = Editor::new(&pe.editor)
                                .bordered(false)
                                .h(relative(1.0))
                                .text_size(px(f32::from(self.config.editor.font_size_px)));
                            if let Some(ref family) = self.config.editor.font_family {
                                editor_el = editor_el.font_family(family.clone());
                            }
                            let prediction_card = is_focused
                                .then(|| self.render_edit_prediction_card(doc_id, cx))
                                .flatten();
                            let inline_blame = (is_focused && self.config.general.inline_blame_enabled)
                                .then(|| {
                                    use gpui_kit::component::input::RopeExt as _;

                                    let editor_ref = pe.editor.read(cx);
                                    let cursor_pos = editor_ref.cursor_position();
                                    let cursor_line_1 = cursor_pos.line.saturating_add(1);
                                    let blame = self.active_blame.as_ref().filter(|b| {
                                        b.doc_id == doc_id.as_str() && b.line_1 == cursor_line_1
                                    })?;
                                    let end_off =
                                        editor_ref.text().line_end_offset(cursor_pos.line as usize);
                                    let end_bounds =
                                        editor_ref.range_to_bounds(&(end_off..end_off))?;
                                    let input_bounds = editor_ref.input_bounds();
                                    let line_h = editor_ref.line_height().unwrap_or(px(20.0));
                                    let anchor_x = end_bounds.origin.x + px(30.0);
                                    let anchor_y = end_bounds.origin.y;
                                    let avail_w = input_bounds.right() - anchor_x - px(16.0);
                                    if anchor_y < input_bounds.top()
                                        || anchor_y + line_h > input_bounds.bottom()
                                        || avail_w < px(110.0)
                                    {
                                        return None;
                                    }
                                    let blame_font_px =
                                        f32::from(self.config.editor.font_size_px).max(11.0);
                                    let blame_font = self
                                        .config
                                        .editor
                                        .font_family
                                        .as_deref()
                                        .map_or_else(
                                            || cx.theme().mono_font_family.clone(),
                                            |f| SharedString::from(f.to_owned()),
                                        );
                                    let blame_el = div()
                                        .max_w(avail_w)
                                        .h(line_h)
                                        .h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .font_family(blame_font)
                                        .text_size(px(blame_font_px))
                                        .line_height(line_h)
                                        .text_color(cx.theme().muted_foreground.opacity(0.85))
                                        .child(
                                            Icon::new(LucideIcon::GitBranch).size(px(13.0)),
                                        )
                                        .child(
                                            div()
                                                .h(line_h)
                                                .line_height(line_h)
                                                .truncate()
                                                .child(SharedString::from(format!(
                                                    "{}, {}",
                                                    blame.author, blame.relative_time
                                                ))),
                                        );
                                    Some(
                                        gpui_kit::anchored()
                                            .position(gpui_kit::point(anchor_x, anchor_y))
                                            .anchor(gpui_kit::Anchor::TopLeft)
                                            .child(blame_el),
                                    )
                                })
                                .flatten();
                            let slash_popover = is_focused
                                .then(|| render_editor_slash_popover(doc_id, &pe.editor, cx))
                                .flatten();
                            let hover_preview = self.render_hovered_editor_image_preview(cx);
                            let hover_doc_id = doc_id.clone();
                            let hover_editor = pe.editor.clone();
                            div()
                                .relative()
                                .size_full()
                                .v_flex()
                                .child(render_editor_subbar(doc_id, &pe.editor, cx))
                                .child(
                                    div()
                                        .id(ElementId::Name(format!("editor-wrap-{}", pane_id.0).into()))
                                        .relative()
                                        .flex_1()
                                        .min_h_0()
                                        .w_full()
                                        .on_mouse_move(cx.listener(move |this, ev: &gpui_kit::gpui::MouseMoveEvent, _, cx| {
                                            this.update_editor_image_hover(
                                                &hover_doc_id,
                                                &hover_editor,
                                                ev.position,
                                                cx,
                                            );
                                        }))
                                        .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                                            if ev.keystroke.modifiers.alt && ev.keystroke.key == "\\" {
                                                this.trigger_edit_prediction_manual(cx);
                                                cx.stop_propagation();
                                                return;
                                            }
                                            if this.edit_prediction_suggestion.is_some() {
                                                if ev.keystroke.key.eq_ignore_ascii_case("tab")
                                                    && !ev.keystroke.modifiers.shift
                                                    && !ev.keystroke.modifiers.control
                                                    && !ev.keystroke.modifiers.alt
                                                {
                                                    if this.accept_edit_prediction(window, cx) {
                                                        cx.stop_propagation();
                                                    }
                                                } else if ev.keystroke.key.eq_ignore_ascii_case("escape")
                                                    && this.dismiss_edit_prediction(cx)
                                                {
                                                    cx.stop_propagation();
                                                }
                                            }
                                        }))
                                        .child(editor_el)
                                        .children(inline_blame)
                                        .children(prediction_card)
                                        .children(slash_popover)
                                        .children(hover_preview),
                                )
                                .into_any_element()
                        } else {
                            div().size_full().into_any_element()
                        }
                    }
                    Some(PaneTab::Preview(doc_id)) => {
                        let content = self
                            .doc_previews
                            .get(doc_id)
                            .unwrap_or(&PreviewContent::Empty);
                        let workspace_root =
                            self.workspace.as_ref().map(|ws| ws.root().to_path_buf());
                        let doc_dir = self
                            .workspace
                            .as_ref()
                            .and_then(|ws| ws.buffer(doc_id))
                            .and_then(|buf| buf.path().parent().map(Path::to_path_buf))
                            .and_then(|rel| workspace_root.as_ref().map(|root| root.join(rel)));
                        let scroll_handle = self
                            .pane_preview_scrolls
                            .get(&pane_id)
                            .cloned()
                            .unwrap_or_default();
                        let image_ctx = self.build_preview_image_context(
                            doc_dir,
                            workspace_root,
                            scroll_handle,
                            cx,
                        );
                        render_preview_pane(
                            content,
                            &image_ctx,
                            self.t(&LocalizedMessage::new(keys::PREVIEW_TITLE)),
                            self.t(&LocalizedMessage::new(keys::PREVIEW_COMPILING)),
                            self.t(&LocalizedMessage::new(keys::PREVIEW_EMPTY)),
                            self.t(&LocalizedMessage::new(keys::PREVIEW_UNSUPPORTED)),
                            cx,
                        )
                        .into_any_element()
                    }
                    Some(PaneTab::Image(doc_id)) => {
                        self.render_image_viewer_pane(doc_id, cx).into_any_element()
                    }
                    Some(PaneTab::Terminal(doc_id)) => self
                        .render_pty_session_element_with_header(doc_id.as_str(), false, window, cx)
                        .unwrap_or_else(|| div().size_full().into_any_element()),
                    None => div().size_full().into_any_element(),
                };

                let has_splits = self.pane_tree.pane_ids().len() > 1;
                div()
                    .id(ElementId::Name(format!("pane-leaf-{}", pane_id.0).into()))
                    .size_full()
                    .relative()
                    .v_flex()
                    .overflow_hidden()
                    .bg(if has_splits && !is_focused {
                        cx.theme().sidebar
                    } else {
                        cx.theme().background
                    })
                    .when(has_splits, |el| el.border_1().border_color(cx.theme().border))
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if this.pane_tree.focused() != Some(pane_id) {
                                this.pane_tree.focus(pane_id);
                                this.refresh_preview_for_active(cx);
                                cx.notify();
                            }
                        }),
                    )
                    .child(self.render_pane_tab_bar(pane_id, tabs, active.as_ref(), is_focused, cx))
                    .child(
                        div()
                            .id(ElementId::Name(format!("pane-body-{}", pane_id.0).into()))
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .relative()
                            .overflow_hidden()
                            .when(has_splits && !is_focused, |el| el.opacity(0.72))
                            .on_drag_move(cx.listener(
                                move |this, event: &DragMoveEvent<DraggedTab>, _, cx| {
                                    if event.bounds.contains(&event.event.position) {
                                        let placement = Self::compute_drop_placement(
                                            event.bounds,
                                            event.event.position,
                                        );
                                        let next = Some((pane_id, placement));
                                        if this.drag_split_target != next {
                                            this.drag_split_target = next;
                                            cx.notify();
                                        }
                                    }
                                },
                            ))
                            .on_drop(cx.listener(move |this, drag: &DraggedTab, window, cx| {
                                let placement = this
                                    .drag_split_target
                                    .and_then(|(id, dir)| (id == pane_id).then_some(dir))
                                    .unwrap_or(DropPlacement::Center);
                                this.handle_tab_drop(
                                    drag.clone(),
                                    pane_id,
                                    placement,
                                    None,
                                    window,
                                    cx,
                                );
                            }))
                            .on_drop(cx.listener(
                                move |this, paths: &gpui_kit::gpui::ExternalPaths, window, cx| {
                                    this.import_external_image_paths(
                                        paths.paths(),
                                        "assets",
                                        true,
                                        window,
                                        cx,
                                    );
                                },
                            ))
                            .child(body)
                            .children(
                                has_drag
                                    .then_some(self.drag_split_target)
                                    .flatten()
                                    .and_then(|(target_id, placement)| {
                                        (target_id == pane_id).then(|| {
                                            Self::render_drop_target_overlay(placement, cx)
                                        })
                                    }),
                            ),
                    )
                    .into_any_element()
            }
        }
    }

    fn update_editor_image_hover(
        &mut self,
        doc_id: &DocumentId,
        editor: &gpui_kit::gpui::Entity<gpui_kit::component::input::EditorState>,
        mouse_pos: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        use gpui_kit::component::input::RopeExt as _;

        if self.hovered_editor_card_active {
            return;
        }
        let Some(ws_root) = self.workspace.as_ref().map(|w| w.root().to_path_buf()) else {
            return;
        };
        let ed = editor.read(cx);
        let bounds = ed.input_bounds();
        if !bounds.contains(&mouse_pos) {
            if self.hovered_editor_image_preview.is_some() {
                self.hovered_editor_image_preview = None;
                cx.notify();
            }
            return;
        }
        let Some(line_h) = ed.line_height() else {
            return;
        };

        // Find which visible line has bounds whose vertical range contains mouse_pos.y
        let text = ed.value();
        let line_count = text.lines().count();
        let mut matched: Option<(String, std::path::PathBuf, Point<Pixels>)> = None;
        let doc_dir = Path::new(doc_id.as_str()).parent();

        for (idx, line) in text.lines().enumerate() {
            let off = ed.text().line_start_offset(idx);
            if let Some(lb) = ed.range_to_bounds(&(off..off))
                && mouse_pos.y >= lb.origin.y
                && mouse_pos.y <= lb.origin.y + line_h
                && let Some(target) = extract_line_image_target(line)
            {
                let rel_cand = doc_dir
                    .filter(|d| !d.as_os_str().is_empty())
                    .map_or_else(|| std::path::PathBuf::from(&target), |d| d.join(&target));
                let abs = if ws_root.join(&rel_cand).is_file() {
                    ws_root.join(&rel_cand)
                } else {
                    ws_root.join(&target)
                };
                if abs.is_file() {
                    let card_w = px(240.);
                    let card_h = px(188.);
                    let x = mouse_pos
                        .x
                        .max(bounds.left() + px(8.))
                        .min((bounds.right() - card_w - px(8.)).max(bounds.left() + px(8.)));
                    let fits_below = lb.origin.y + line_h + card_h <= bounds.bottom();
                    let y = if fits_below {
                        lb.origin.y + line_h
                    } else {
                        (lb.origin.y - card_h).max(bounds.top())
                    };
                    matched = Some((target, abs, gpui_kit::point(x, y)));
                }
                break;
            }
            if idx + 1 >= line_count {
                break;
            }
        }

        let next = matched;
        let changed = match (&self.hovered_editor_image_preview, &next) {
            (None, None) => false,
            (Some((t1, _, _)), Some((t2, _, _))) => t1 != t2,
            _ => true,
        };
        if changed {
            self.hovered_editor_image_preview = next;
            cx.notify();
        }
    }

    fn render_hovered_editor_image_preview(
        &self,
        cx: &Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let (target, abs_path, pos) = self.hovered_editor_image_preview.as_ref()?;
        let theme = cx.theme();
        let abs_click = abs_path.clone();
        Some(
            gpui_kit::anchored()
                .position(*pos)
                .anchor(gpui_kit::Anchor::TopLeft)
                .child(
                    div()
                        .id("editor-image-hovercard")
                        .flex_none()
                        .w(px(240.))
                        .p_2()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.popover)
                        .shadow_md()
                        .v_flex()
                        .gap_1p5()
                        .cursor_pointer()
                        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            this.hovered_editor_card_active = *hovered;
                            if !*hovered {
                                this.hovered_editor_image_preview = None;
                            }
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.hovered_editor_card_active = false;
                            this.hovered_editor_image_preview = None;
                            this.image_viewer_zoom = 1.0;
                            this.image_viewer_pan = Point::default();
                            this.preview_image_path = Some(abs_click.clone());
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w_full()
                                .h(px(140.))
                                .rounded(theme.radius)
                                .bg(theme.muted.opacity(0.35))
                                .flex()
                                .items_center()
                                .justify_center()
                                .overflow_hidden()
                                .child(
                                    img(abs_path.clone())
                                        .max_w(px(224.))
                                        .max_h(px(136.))
                                        .object_fit(ObjectFit::Contain),
                                ),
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
                                        .text_color(theme.muted_foreground)
                                        .truncate()
                                        .child(SharedString::from(target.clone())),
                                )
                                .child(
                                    Icon::new(LucideIcon::Maximize2)
                                        .xsmall()
                                        .text_color(theme.primary),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn extract_line_image_target(line: &str) -> Option<String> {
    if let Some(pos) = line.find("![")
        && let Some(close_alt) = line[pos + 2..].find("](")
    {
        let start = pos + 2 + close_alt + 2;
        if let Some(close_paren) = line[start..].find(')') {
            let raw = line[start..start + close_paren].trim();
            let target = raw.split_whitespace().next().unwrap_or(raw);
            if !target.is_empty() && !target.starts_with("http") {
                return Some(target.to_owned());
            }
        }
    }
    if let Some(pos) = line.find("#image")
        && let Some(q1) = line[pos + 6..].find('"')
    {
        let start = pos + 6 + q1 + 1;
        if let Some(q2) = line[start..].find('"') {
            let target = line[start..start + q2].trim();
            if !target.is_empty() && !target.starts_with("http") {
                return Some(target.to_owned());
            }
        }
    }
    None
}
