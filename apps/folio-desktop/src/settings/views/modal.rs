//! Dynamic, animated floating modal wrapper for the Settings view.
//!
//! Hosted in `FolioShell`'s overlay stack *below* `font_picker_modal` so font and
//! color pickers always render cleanly above the modal with zero z-index conflicts.

use crate::layout_metrics::LayoutMetrics;
use crate::shell::FolioShell;
use gpui_kit::base::StyledExt as _;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, black, div, px,
};

impl FolioShell {
    /// Renders the Settings UI as a centered floating modal sized dynamically from `LayoutMetrics`.
    pub(crate) fn render_settings_modal(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let motion = cx.theme().motion_tokens().clone();
        let sample = Presence::new("settings-floating-modal", self.settings_open)
            .transition(Transition::new(motion.duration_fast).easing(motion.easing_move))
            .sample(window, cx);
        let progress = sample.progress.clamp(0.0, 1.0);
        if !self.settings_open && progress <= 0.001 {
            return None;
        }

        let metrics = LayoutMetrics::from_window(window);
        let modal_w = (metrics.viewport_w * 0.78).clamp(520.0, 1080.0);
        let modal_h = (metrics.viewport_h * 0.82).clamp(420.0, 780.0);
        let backdrop_alpha = 0.48 * progress;

        let modal_surface = div()
            .id("settings-modal-surface")
            .w(px(modal_w))
            .h(px(modal_h))
            .max_w(px((metrics.viewport_w - 32.0).max(320.0)))
            .max_h(px((metrics.viewport_h - 32.0).max(320.0)))
            .v_flex()
            .overflow_hidden()
            .rounded(cx.theme().radius_lg)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .shadow_xl()
            .opacity(progress)
            .on_click(|_, _, cx| {
                cx.stop_propagation();
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") && this.font_picker_target.is_none()
                {
                    this.settings_open = false;
                    cx.notify();
                }
            }))
            .child(self.render_settings_view(cx));

        let backdrop = div()
            .id("settings-modal-backdrop")
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(black().opacity(backdrop_alpha))
            .on_click(cx.listener(|this, _, _, cx| {
                if this.font_picker_target.is_none() {
                    this.settings_open = false;
                    cx.notify();
                }
            }))
            .child(modal_surface);

        Some(backdrop.into_any_element())
    }
}
