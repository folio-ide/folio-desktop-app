//! Centralized responsive window metrics and desktop breakpoints for Folio.
//!
//! Keeps layout adaptation consistent across Home, Onboarding, and catalog grids
//! without duplicating `window.viewport_size()` math in individual views.

use gpui_kit::gpui::Window;

/// Window width tiers for desktop responsive adaptation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutTier {
    /// Narrow windows (`< 768 px`).
    Compact,
    /// Standard laptop/desktop windows (`768..=1280 px`).
    Medium,
    /// Wide desktop monitors (`> 1280 px`).
    Expanded,
}

/// Snapshot of logical viewport dimensions and derived fluid sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutMetrics {
    /// Logical window viewport width in pixels.
    pub viewport_w: f32,
    /// Logical window viewport height in pixels.
    pub viewport_h: f32,
    /// Active responsive tier derived from `viewport_w`.
    pub tier: LayoutTier,
}

impl LayoutMetrics {
    /// Reads the current window's logical viewport dimensions.
    #[must_use]
    pub(crate) fn from_window(window: &Window) -> Self {
        let size = window.viewport_size();
        Self::from_dimensions(f32::from(size.width), f32::from(size.height))
    }

    /// Computes metrics from explicit logical dimensions (also used by unit tests).
    #[must_use]
    pub(crate) fn from_dimensions(viewport_w: f32, viewport_h: f32) -> Self {
        let w = viewport_w.max(320.0);
        let h = viewport_h.max(240.0);
        let tier = if w < 768.0 {
            LayoutTier::Compact
        } else if w <= 1280.0 {
            LayoutTier::Medium
        } else {
            LayoutTier::Expanded
        };
        Self {
            viewport_w: w,
            viewport_h: h,
            tier,
        }
    }

    /// Fluid available content width inside Home (after sidebar and horizontal padding).
    #[must_use]
    pub(crate) fn home_available_width(self) -> f32 {
        let sidebar_w = if self.tier == LayoutTier::Compact {
            190.0
        } else {
            240.0
        };
        (self.viewport_w - sidebar_w - 64.0).max(320.0)
    }

    /// Fluid width for the animated Folio wordmark in Home, adapting to both width and height.
    #[must_use]
    pub(crate) fn home_logo_width(self) -> f32 {
        let by_w = self.home_available_width() * 0.28;
        let by_h = self.viewport_h * 0.28;
        by_w.min(by_h).clamp(150.0, 320.0)
    }

    /// Fluid `max_w` for the Home composer and hero text block.
    #[must_use]
    pub(crate) fn home_composer_max_width(self) -> f32 {
        let avail = self.home_available_width();
        (avail * 0.78).min(avail).clamp(320.0, 780.0)
    }

    /// Fluid vertical gap between hero and composer in the Home empty state.
    #[must_use]
    pub(crate) fn home_compose_gap(self) -> f32 {
        (self.viewport_h * 0.032).clamp(14.0, 32.0)
    }

    /// Fluid horizontal padding for the Home compose canvas.
    #[must_use]
    pub(crate) fn home_compose_px(self) -> f32 {
        (self.home_available_width() * 0.04).clamp(16.0, 40.0)
    }

    /// Approximate vertical offset from the bottom edge to the centered empty composer,
    /// used to animate the composer smoothly downward when a conversation starts.
    #[must_use]
    pub(crate) fn home_compose_center_offset(self) -> f32 {
        ((self.viewport_h - 320.0) * 0.34).clamp(32.0, 220.0)
    }

    /// Fluid sidebar width for the onboarding flow.
    #[must_use]
    pub(crate) fn onboarding_sidebar_width(self) -> f32 {
        (self.viewport_w * 0.22).clamp(220.0, 300.0)
    }

    /// Fluid maximum container width for onboarding content and footer.
    #[must_use]
    pub(crate) fn onboarding_max_width(self) -> f32 {
        (self.viewport_w * 0.80).clamp(640.0, 1120.0)
    }

    /// Fluid maximum width for centered Home/Settings/Project pages.
    #[must_use]
    pub(crate) fn page_content_max_width(self) -> f32 {
        (self.viewport_w * 0.72).clamp(560.0, 1040.0)
    }

    /// Fluid maximum width for large modal dialogs.
    #[must_use]
    pub(crate) fn modal_max_width(self) -> f32 {
        (self.viewport_w * 0.84).clamp(520.0, 1060.0)
    }

    /// Fluid default height for the bottom dock (Issues / Terminal).
    #[must_use]
    pub(crate) fn bottom_dock_height(self) -> f32 {
        (self.viewport_h * 0.28).clamp(150.0, 340.0)
    }

    /// Fluid maximum height for the bottom dock (Issues / Terminal).
    #[must_use]
    pub(crate) fn bottom_dock_max_height(self) -> f32 {
        (self.viewport_h * 0.65).clamp(320.0, 620.0)
    }

    /// Computes horizontal space remaining after optional sidebars and chrome.
    #[must_use]
    pub(crate) fn available_width(
        self,
        sidebar_open: bool,
        agent_open: bool,
        extra_px: f32,
        min_w: f32,
    ) -> f32 {
        let sidebar_w = if sidebar_open { 236.0 } else { 0.0 };
        let agent_w = if agent_open { 360.0 } else { 0.0 };
        (self.viewport_w - sidebar_w - agent_w - extra_px).max(min_w)
    }

    /// Computes responsive column count for a card grid given available width,
    /// minimum/target card width, gap, and optional upper bound.
    #[must_use]
    pub(crate) fn grid_columns(
        avail_w: f32,
        card_w: f32,
        gap: f32,
        max_cols: Option<usize>,
    ) -> usize {
        let safe_avail = avail_w.max(card_w);
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let raw = ((safe_avail + gap) / (card_w + gap)).floor().max(1.0) as usize;
        match max_cols {
            Some(cap) => raw.min(cap.max(1)),
            None => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_tiers_and_clamps_fluid_sizes() {
        let compact = LayoutMetrics::from_dimensions(640.0, 480.0);
        assert_eq!(compact.tier, LayoutTier::Compact);
        assert_eq!(compact.home_logo_width(), 150.0);
        assert_eq!(compact.home_composer_max_width(), 320.0);
        assert_eq!(compact.onboarding_sidebar_width(), 220.0);
        assert!(compact.home_compose_gap() >= 14.0 && compact.home_compose_gap() <= 32.0);
        assert!(compact.home_compose_center_offset() >= 32.0);

        let medium = LayoutMetrics::from_dimensions(1100.0, 720.0);
        assert_eq!(medium.tier, LayoutTier::Medium);
        assert!(medium.home_logo_width() > 190.0 && medium.home_logo_width() < 240.0);
        assert!(medium.home_composer_max_width() > 580.0 && medium.home_composer_max_width() < 700.0);

        let expanded = LayoutMetrics::from_dimensions(1920.0, 1080.0);
        assert_eq!(expanded.tier, LayoutTier::Expanded);
        assert_eq!(expanded.home_logo_width(), 302.4);
        assert_eq!(expanded.home_composer_max_width(), 780.0);
        assert_eq!(expanded.home_compose_center_offset(), 220.0);
        assert_eq!(expanded.onboarding_max_width(), 1120.0);
        assert_eq!(expanded.page_content_max_width(), 1040.0);
        assert_eq!(expanded.modal_max_width(), 1060.0);
        assert_eq!(expanded.available_width(true, true, 40.0, 200.0), 1284.0);
    }

    #[test]
    fn computes_grid_columns_with_and_without_cap() {
        assert_eq!(LayoutMetrics::grid_columns(300.0, 360.0, 16.0, Some(3)), 1);
        assert_eq!(LayoutMetrics::grid_columns(760.0, 360.0, 16.0, Some(3)), 2);
        assert_eq!(LayoutMetrics::grid_columns(1600.0, 360.0, 16.0, Some(3)), 3);
        assert_eq!(LayoutMetrics::grid_columns(1600.0, 360.0, 16.0, None), 4);
    }
}
