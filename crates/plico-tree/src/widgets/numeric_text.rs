//! Single-line numeric content transitions. Source: MyGO ui/content.go,
//! revision 2b2ff53d (MIT), see licenses/MyGo-MIT.txt.

use plico::{Animation, SpringOptions, ValueChannel};

use crate::{
    Position, Ui,
    widgets::{row, text},
};

struct Replacement {
    current: String,
    previous: String,
    channel: ValueChannel,
    down: bool,
}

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
/// upwards (downwards when `down`). Assistive technology reads the target
/// value throughout the transition.
#[track_caller]
pub fn numeric_text(ui: &mut Ui<'_>, value: &str, down: bool) {
    numeric_text_with(
        ui,
        value,
        down,
        Animation {
            spring: SpringOptions::CONTENT_REPLACEMENT,
            ..Animation::SMOOTH
        },
    );
}

/// A numeric content transition using an explicit spring or tween.
#[track_caller]
pub fn numeric_text_with(ui: &mut Ui<'_>, value: &str, down: bool, animation: Animation) {
    animation.validate();
    let now = ui.now();
    ui.local(
        || Replacement {
            current: value.to_owned(),
            previous: String::new(),
            channel: ValueChannel::new(1., now),
            down,
        },
        |rec, ui| {
            if rec.current != value {
                std::mem::swap(&mut rec.current, &mut rec.previous);
                rec.current.clear();
                rec.current.push_str(value);
                rec.channel = ValueChannel::new(0., now);
                rec.down = down;
            }
            let (progress, moving) = rec.channel.sample(now, 1., animation, false);
            let k = progress.clamp(0., 1.);
            if moving {
                ui.request_animation_frame();
            } else {
                rec.previous.clear();
            }
            let line = f32::from(ui.theme().metrics.font_size) * 1.4;
            row().position(Position::Relative).show(ui, |ui| {
                text(value).opacity(if moving { 0. } else { 1. }).show(ui);
                if moving {
                    let still = ui.display_preferences().reduce_motion;
                    let (pre, suf) = if still {
                        (0, 0)
                    } else {
                        common_ends(&rec.previous, value)
                    };
                    let old = &rec.previous[pre..rec.previous.len() - suf];
                    let new = &value[pre..value.len() - suf];
                    let travel = if still {
                        0.
                    } else if rec.down {
                        -0.6 * line
                    } else {
                        0.6 * line
                    };
                    row().absolute(0., 0.).show(ui, |ui| {
                        if pre > 0 {
                            text(&value[..pre]).semantic_hidden().show(ui);
                        }
                        row().position(Position::Relative).show(ui, |ui| {
                            row().translate(0., travel * (1. - k)).show(ui, |ui| {
                                text(new).opacity(k).semantic_hidden().show(ui);
                            });
                            row()
                                .absolute(0., 0.)
                                .translate(0., -travel * k)
                                .show(ui, |ui| {
                                    text(old).opacity(1. - k).semantic_hidden().show(ui);
                                });
                        });
                        if suf > 0 {
                            text(&value[value.len() - suf..]).semantic_hidden().show(ui);
                        }
                    });
                }
            });
        },
    );
}
