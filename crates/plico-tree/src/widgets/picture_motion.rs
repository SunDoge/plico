//! Retained picture replacement follows MyGO ui/content.go (e577a4d7, MIT).
//! See licenses/MyGo-MIT.txt.

use std::{cell::RefCell, time::Duration};

use kurbo::{Affine, Rect};

use crate::{PaintCx, Scene};

struct Replacement<T> {
    old: T,
    started: Duration,
}

pub(super) struct PictureMotion<T>(RefCell<Option<Box<Replacement<T>>>>);

impl<T> Default for PictureMotion<T> {
    fn default() -> Self {
        Self(RefCell::new(None))
    }
}

impl<T> PictureMotion<T> {
    pub(super) fn replace(&mut self, old: Option<T>, started: Option<Duration>) {
        *self.0.get_mut() = old
            .zip(started)
            .map(|(old, started)| Box::new(Replacement { old, started }));
    }

    pub(super) fn paint(
        &self,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
        current: Option<&T>,
        icon: bool,
        draw: impl Fn(&mut Scene, &T, Rect, f32, Affine),
    ) {
        let bounds = cx.rect();
        let mut replacement = self.0.borrow_mut();
        if let Some(motion) = replacement.as_deref() {
            let physics = plico::SpringOptions::CONTENT_REPLACEMENT.physics();
            let elapsed = cx.now().saturating_sub(motion.started);
            let (remaining, velocity) = physics.sample(1., 0., elapsed.as_secs_f64());
            if !physics.at_rest(remaining, velocity) {
                cx.repaint_next_frame();
                let progress = (1. - remaining).clamp(0., 1.) as f32;
                let scale = icon && !cx.display_preferences().reduce_motion;
                if progress < 1. {
                    let size = if scale { 1. - 0.5 * progress } else { 1. };
                    draw(
                        scene,
                        &motion.old,
                        bounds,
                        1. - progress,
                        centered_scale(bounds, size),
                    );
                }
                if let Some(current) = current
                    && progress > 0.
                {
                    let size = if scale { 0.5 + 0.5 * progress } else { 1. };
                    draw(
                        scene,
                        current,
                        bounds,
                        progress,
                        centered_scale(bounds, size),
                    );
                }
                return;
            }
            *replacement = None;
        }
        if let Some(current) = current {
            draw(scene, current, bounds, 1., Affine::IDENTITY);
        }
    }
}

fn centered_scale(bounds: Rect, scale: f32) -> Affine {
    let center = bounds.center().to_vec2();
    Affine::translate(center) * Affine::scale(f64::from(scale)) * Affine::translate(-center)
}
