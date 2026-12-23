//! Split-view layout model.
//!
//! Rendering two live pages side by side is limited by the current Servo
//! embedding API: a [`WebView`](servo) paints the whole rendering context, so
//! there is no per-pane viewport yet (two side-by-side views would need two
//! windows or upstream support). This module models the layout so the shell
//! and its future chrome can share it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitOrientation {
    /// Two panes side by side.
    SideBySide,
    /// Two panes stacked.
    Stacked,
}

impl SplitOrientation {
    pub fn label(self) -> &'static str {
        match self {
            Self::SideBySide => "Side by side",
            Self::Stacked => "Stacked",
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::SideBySide => Self::Stacked,
            Self::Stacked => Self::SideBySide,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Primary,
    Secondary,
}

impl Pane {
    pub fn other(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }
}

pub const MIN_RATIO: f32 = 0.2;
pub const MAX_RATIO: f32 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub struct SplitView {
    enabled: bool,
    orientation: SplitOrientation,
    ratio: f32,
    active: Pane,
}

impl Default for SplitView {
    fn default() -> Self {
        Self {
            enabled: false,
            orientation: SplitOrientation::SideBySide,
            ratio: 0.5,
            active: Pane::Primary,
        }
    }
}

impl SplitView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Toggles split view and returns the new state.
    pub fn toggle(&mut self) -> bool {
        self.enabled = !self.enabled;
        if !self.enabled {
            self.active = Pane::Primary;
        }
        self.enabled
    }

    pub fn orientation(&self) -> SplitOrientation {
        self.orientation
    }

    pub fn set_orientation(&mut self, orientation: SplitOrientation) {
        self.orientation = orientation;
    }

    pub fn flip_orientation(&mut self) {
        self.orientation = self.orientation.flipped();
    }

    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// Sets the primary pane's share of the space (clamped to 20%-80%).
    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = if ratio.is_finite() {
            ratio.clamp(MIN_RATIO, MAX_RATIO)
        } else {
            0.5
        };
    }

    pub fn active(&self) -> Pane {
        self.active
    }

    pub fn focus(&mut self, pane: Pane) {
        self.active = pane;
    }

    pub fn focus_other(&mut self) {
        self.active = self.active.other();
    }

    /// Pixel sizes of `(primary, secondary)` for a total extent.
    pub fn pane_sizes(&self, total: f32) -> (f32, f32) {
        let primary = (total * self.ratio).round().clamp(0.0, total);
        (primary, total - primary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_tracks_state() {
        let mut split = SplitView::new();
        assert!(!split.is_enabled());
        assert!(split.toggle());
        split.focus(Pane::Secondary);
        assert!(!split.toggle());
        assert_eq!(split.active(), Pane::Primary);
    }

    #[test]
    fn ratio_is_clamped_and_sizes_add_up() {
        let mut split = SplitView::new();
        split.set_ratio(0.05);
        assert_eq!(split.ratio(), MIN_RATIO);
        split.set_ratio(5.0);
        assert_eq!(split.ratio(), MAX_RATIO);

        split.set_ratio(0.5);
        let (primary, secondary) = split.pane_sizes(1280.0);
        assert_eq!(primary + secondary, 1280.0);
        assert_eq!(primary, 640.0);

        split.set_ratio(f32::NAN);
        assert_eq!(split.ratio(), 0.5);
    }

    #[test]
    fn orientation_flips() {
        let mut split = SplitView::new();
        assert_eq!(split.orientation(), SplitOrientation::SideBySide);
        split.flip_orientation();
        assert_eq!(split.orientation(), SplitOrientation::Stacked);
        split.set_orientation(SplitOrientation::SideBySide);
        assert_eq!(split.orientation(), SplitOrientation::SideBySide);
    }
}
