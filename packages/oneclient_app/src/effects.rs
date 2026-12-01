//! One global switch for the expensive visual effects.
//!
//! Low-performance mode is on by default and is meant for 4 GB machines: no
//! animation clock, no backdrop blur and no drop shadows. Components call the
//! helpers below instead of `shadow`/`backdrop_blur` directly.

use std::sync::atomic::{AtomicBool, Ordering};

use freya::prelude::*;

static LOW_PERFORMANCE: AtomicBool = AtomicBool::new(true);

pub fn set_low_performance(enabled: bool) {
    LOW_PERFORMANCE.store(enabled, Ordering::Relaxed);
}

#[must_use]
pub fn low_performance() -> bool {
    LOW_PERFORMANCE.load(Ordering::Relaxed)
}

/// The soft ember glow used on primary buttons, the active nav item, the
/// selected card, focused inputs and the play button. Only applied when
/// low-performance mode is off, so the flat ember border still carries the
/// look on a 4 GB machine.
#[must_use]
pub fn ember_glow() -> Shadow {
    Shadow::new()
        .color(Color::from_argb(82, 255, 107, 26))
        .blur(16.)
        .spread(0.)
        .x(0.)
        .y(4.)
}

/// A fainter amber glow for progress fills.
#[must_use]
pub fn amber_glow() -> Shadow {
    Shadow::new()
        .color(Color::from_argb(60, 255, 169, 77))
        .blur(12.)
        .spread(0.)
        .x(0.)
        .y(0.)
}

pub trait LowPerformanceExt: Sized {
    /// Applies `shadow` unless low-performance mode is on.
    fn low_perf_shadow(self, shadow: impl Into<Shadow>) -> Self;

    /// Applies `backdrop_blur` unless low-performance mode is on.
    fn low_perf_blur(self, radius: f32) -> Self;
}

impl LowPerformanceExt for Rect {
    fn low_perf_shadow(mut self, shadow: impl Into<Shadow>) -> Self {
        if !low_performance() {
            self = self.shadow(shadow);
        }
        self
    }

    fn low_perf_blur(mut self, radius: f32) -> Self {
        if !low_performance() {
            self = self.backdrop_blur(radius);
        }
        self
    }
}
