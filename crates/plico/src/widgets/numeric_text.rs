//! Single-line numeric content transitions. Source: MyGO ui/content.go,
//! revision 2b2ff53d (MIT), see licenses/MyGo-MIT.txt.
use crate::{Animation, SpringOptions, motion::ValueChannel, prelude::*};
use std::{cell::RefCell, time::Duration};

struct Replacement {
    current: String,
    previous: String,
    channel: ValueChannel,
    down: bool,
}

// Byte lengths ending at complete Unicode scalars, with disjoint ends.
fn common_ends(old: &str, new: &str) -> (usize, usize) {
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    (prefix, suffix)
}

/// Animate a formatted single-line value. The unchanged prefix stays in
/// place, the suffix slides to its new position, and changed characters roll
/// upwards (downwards when `down`). Font size and weight are inherited.
/// Assistive technology reads the target value throughout the transition.
#[component]
pub fn numeric_text(cx: &mut UiContext, value: &str, down: bool) {
    numeric_text_with(
        cx,
        value,
        down,
        Animation {
            spring: SpringOptions {
                duration: Duration::from_millis(350),
                ..SpringOptions::SMOOTH
            },
            ..Animation::SMOOTH
        },
    );
}

/// A numeric content transition using an explicit spring or tween.
#[component]
#[rustfmt::skip]
pub fn numeric_text_with(cx: &mut UiContext, value: &str, down: bool, animation: Animation) {
    animation.validate();
    let now = cx.now();
    let state = cx.state(|| {
        RefCell::new(Replacement {
            current: value.to_owned(),
            previous: String::new(),
            channel: ValueChannel::new(1., now),
            down,
        })
    });
    let slot = state.read();
    let mut rec = slot.borrow_mut();
    if rec.current != value {
        let rec = &mut *rec;
        std::mem::swap(&mut rec.current, &mut rec.previous);
        rec.current.clear();
        rec.current.push_str(value);
        rec.channel = ValueChannel::new(0., now);
        rec.down = down;
    }
    // Reduced motion keeps the crossfade, with no displacement.
    let (progress, moving) = rec.channel.sample(now, 1., animation, false);
    let k = progress.clamp(0., 1.);
    if moving {
        cx.request_animation_frame();
    } else {
        rec.previous.clear();
    }
    row(cx).position(Position::Relative) + |cx| {
        text(cx, value).no_wrap().opacity(if moving { 0. } else { 1. });
        if moving {
            let line = cx.layout_size().map_or(0., |size| size[1]);
            let still = cx.display_preferences().reduce_motion;
            let (pre, suf) = if still { (0, 0) } else { common_ends(&rec.previous, value) };
            let old = &rec.previous[pre..rec.previous.len() - suf];
            let new = &value[pre..value.len() - suf];
            let travel = if still {
                0.
            } else if rec.down { -0.6 * line } else { 0.6 * line };
            row(cx).absolute(0., 0.).semantic_hidden(true) + |cx| {
                if pre > 0 {
                    text(cx, &value[..pre]).no_wrap().unselectable();
                }
                let mut old_width = 0.;
                let mut new_width = 0.;
                row(cx).position(Position::Relative) + |cx| {
                    new_width = cx.layout_size().map_or(0., |size| size[0]);
                    text(cx, new).no_wrap().unselectable().opacity(k).translate(0., travel * (1. - k));
                    row(cx).absolute(0., 0.) + |cx| {
                        old_width = cx.layout_size().map_or(0., |size| size[0]);
                        text(cx, old).no_wrap().unselectable().opacity(1. - k)
                            .translate(0., -travel * k);
                    };
                };
                if suf > 0 {
                    text(cx, &value[value.len() - suf..]).no_wrap().unselectable()
                        .translate((old_width - new_width) * (1. - k), 0.);
                }
            };
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stationary_ends_preserve_unicode_and_never_overlap() {
        for (old, new, prefix, suffix) in [
            ("120", "130", "1", "0"),
            ("90", "100", "", "0"),
            ("100", "10", "10", ""),
            ("¥９円", "¥８円", "¥", "円"),
            ("-1", "1", "", "1"),
            ("", "1", "", ""),
        ] {
            assert_eq!(common_ends(old, new), (prefix.len(), suffix.len()));
        }
    }
}
