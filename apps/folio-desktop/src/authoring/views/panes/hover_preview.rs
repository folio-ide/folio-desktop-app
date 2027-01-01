use crate::shell::FolioShell;
use folio_kernel::DocumentId;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::gpui::{
    Context, InteractiveElement as _, IntoElement as _, ObjectFit, ParentElement as _, Pixels, Point,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, img, px,
};
use std::path::Path;

impl FolioShell {
    pub(super) fn update_editor_image_hover(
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

        let rope = ed.text();
        let line_count = rope.len_lines();
        let mut matched: Option<(String, std::path::PathBuf, Point<Pixels>)> = None;
        let doc_dir = Path::new(doc_id.as_str()).parent();

        // Binary search the line under `mouse_pos.y` instead of scanning the full file on every mouse move.
        let mut lo = 0usize;
        let mut hi = line_count;
        let mut hit: Option<(usize, gpui_kit::Bounds<Pixels>)> = None;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let off = rope.line_start_offset(mid);
            let Some(lb) = ed.range_to_bounds(&(off..off)) else {
                // Soft-wrapped/scrolled line outside layout cache: fall back cleanly without allocating.
                break;
            };
            if mouse_pos.y < lb.origin.y {
                hi = mid;
            } else if mouse_pos.y > lb.origin.y + line_h {
                lo = mid + 1;
            } else {
                hit = Some((mid, lb));
                break;
            }
        }

        if let Some((idx, lb)) = hit {
            let line = rope.line(idx);
            let line_str = line.to_string();
            if let Some(target) = extract_line_image_target(&line_str) {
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

    pub(super) fn render_hovered_editor_image_preview(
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
