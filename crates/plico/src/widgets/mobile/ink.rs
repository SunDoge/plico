//! Material press feedback from MyGO ui/mobile/ink.go (MIT, 2b2ff53d).
use crate::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
struct Ripple {
    origin: [f32; 2],
    start: Duration,
    release: Option<Duration>,
}

impl Ripple {
    fn sample(self, now: Duration, [w, h]: [f32; 2]) -> (f32, f32, bool) {
        let elapsed = now.saturating_sub(self.start).as_secs_f32();
        let t = (elapsed / 0.225).min(1.);
        let [x, y] = self.origin;
        let radius = x.max(w - x).hypot(y.max(h - y)) * (1. - (1. - t).powi(2));
        let alpha = self.release.map_or(1., |end| {
            (1. - now.saturating_sub(end).as_secs_f32() / 0.150).max(0.)
        });
        (
            radius,
            0.2 * alpha,
            alpha > 0. && (t < 1. || self.release.is_some()),
        )
    }
}

/// Draw last inside a pressable container. Ink stays within its bounds;
/// clipping the container also clips ink to its rounded corners.
#[component]
pub fn ink(cx: &mut UiContext) {
    let state = cx.state(|| None::<Ripple>);
    let mut ripple = state.get();
    let now = cx.now();
    let size = cx.layout_size().unwrap_or_default();
    if cx.pressed() {
        if ripple.is_none_or(|r| r.release.is_some()) {
            let [x, y] = cx.pointer_press_fraction().unwrap_or([0.5, 0.5]);
            ripple = Some(Ripple {
                origin: [x * size[0], y * size[1]],
                start: now,
                release: None,
            });
        }
    } else if let Some(r) = &mut ripple {
        r.release.get_or_insert(now);
    }
    if let Some(r) = ripple {
        let (radius, opacity, animate) = r.sample(now, size);
        if opacity > 0. {
            column(cx)
                .absolute(0., 0.)
                .width_percent(100.)
                .height_percent(100.)
                .clip(true)
                .children(|cx| {
                    column(cx)
                        .absolute(r.origin[0] - radius, r.origin[1] - radius)
                        .width(radius * 2.)
                        .height(radius * 2.)
                        .radius(radius)
                        .background(Color::Literal(0x808080))
                        .background_alpha(opacity)
                        .end();
                });
            if animate {
                cx.request_animation_frame();
            }
        } else {
            ripple = None;
        }
    }
    state.commit(ripple);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expands_from_contact_and_stops_after_release() {
        let ms = Duration::from_millis;
        let mut ripple = Ripple {
            origin: [0., 0.],
            start: ms(10),
            release: None,
        };
        let size = [30., 40.];
        assert_eq!(ripple.sample(ms(10), size), (0., 0.2, true));
        assert_eq!(ripple.sample(ms(235), size), (50., 0.2, false));
        ripple.release = Some(ms(250));
        assert_eq!(ripple.sample(ms(325), size), (50., 0.1, true));
        assert_eq!(ripple.sample(ms(400), size), (50., 0., false));
    }
}
