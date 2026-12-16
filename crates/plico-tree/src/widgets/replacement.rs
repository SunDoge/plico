//! Retain outgoing content until its opacity settles, as in MyGO ui/transition.go.
//! The parent chooses visibility, so the same keyed subtree can reverse in place.
use super::{Flex, column};
use crate::Ui;
use plico::Animation;
use std::hash::Hash;

#[must_use]
pub struct Presence {
    open: bool,
    timing: Animation,
    offset: (f32, f32),
}

/// Keep declaring this site even when closed. First mount uses the initial state.
pub fn presence(open: bool) -> Presence {
    Presence {
        open,
        timing: Animation::SMOOTH,
        offset: (0., 0.),
    }
}

impl Presence {
    pub fn animation(mut self, timing: Animation) -> Self {
        self.timing = timing;
        self
    }

    /// Offset at zero opacity in logical pixels.
    pub fn slide(mut self, x: f32, y: f32) -> Self {
        self.offset = (x, y);
        self
    }

    fn layer(&self, alpha: f32, exiting: bool) -> Flex {
        let t = 1. - alpha;
        column()
            .opacity(alpha)
            .translate(self.offset.0 * t, self.offset.1 * t)
            .inert(exiting)
    }

    /// The closure still builds during exit. Its result is only returned while open.
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        ui.animated_list(
            self.open.then_some(((), 1.)),
            self.timing,
            |ui, _, frames| {
                let frame = frames.first()?;
                let result = self.layer(frame.presence, frame.exiting).show(ui, body);
                self.open.then_some(result.inner)
            },
        )
    }
}

#[must_use]
pub struct AnimatedContent<K> {
    key: K,
    transition: Presence,
}

/// Build by value, including outgoing values until their transitions settle.
/// Only the current value contributes to layout and accepts input.
pub fn animated_content<K>(key: K) -> AnimatedContent<K> {
    AnimatedContent {
        key,
        transition: presence(true),
    }
}

impl<K: Copy + Hash + Eq + 'static> AnimatedContent<K> {
    pub fn animation(mut self, timing: Animation) -> Self {
        self.transition = self.transition.animation(timing);
        self
    }

    pub fn slide(mut self, x: f32, y: f32) -> Self {
        self.transition = self.transition.slide(x, y);
        self
    }

    pub fn show(self, ui: &mut Ui<'_>, mut body: impl FnMut(&mut Ui<'_>, K)) {
        let timing = self.transition.timing;
        ui.animated_list([(self.key, 1.)], timing, |ui, _, frames| {
            column().clip(true).animate_layout(timing).show(ui, |ui| {
                for frame in frames.iter().rev() {
                    let layer = self
                        .transition
                        .layer(frame.presence, frame.exiting)
                        .key(frame.key);
                    let layer = if frame.exiting {
                        layer.absolute(0., 0.)
                    } else {
                        layer
                    };
                    layer.show(ui, |ui| body(ui, frame.key));
                }
            });
        });
    }
}
