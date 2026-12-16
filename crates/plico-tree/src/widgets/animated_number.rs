//! Place-value reels. Keep individual glyphs at their resting font size;
//! only their presentation moves, including when the decimal point shifts.
use crate::{
    Ui,
    widgets::{column, row, text},
};
use plico::{Animation, ValueChannel};

#[must_use]
pub struct AnimatedNumber {
    value: f64,
    precision: usize,
    grouping: bool,
    font: f32,
    weight: u16,
    digit: f32,
    mark: f32,
    height: f32,
    timing: Animation,
}

pub fn animated_number(value: f64) -> AnimatedNumber {
    AnimatedNumber {
        value,
        precision: 0,
        grouping: false,
        font: 20.,
        weight: 500,
        digit: 12.,
        mark: 6.,
        height: 24.,
        timing: Animation::SMOOTH,
    }
}

struct Reel {
    glyph: u8,
    target: f32,
    value: ValueChannel,
    alpha: ValueChannel,
}

#[derive(Default)]
struct Reels {
    previous: Option<f64>,
    // Slot indices relative to the decimal point, including group separators.
    slots: std::collections::BTreeMap<i32, Reel>,
}

impl AnimatedNumber {
    pub fn precision(mut self, digits: usize) -> Self {
        self.precision = digits.min(16);
        self
    }
    pub fn grouping(mut self, enabled: bool) -> Self {
        self.grouping = enabled;
        self
    }
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }
    pub fn animation(mut self, timing: Animation) -> Self {
        self.timing = timing;
        self
    }
    pub fn font_size(mut self, size: f32) -> Self {
        self.font = size;
        self.cell_size(size * 0.6, size * 0.3, size * 1.2)
    }
    /// Fixed advances in DIPs for digits, punctuation and line height.
    pub fn cell_size(mut self, digit: f32, mark: f32, height: f32) -> Self {
        self.digit = digit;
        self.mark = mark;
        self.height = height;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        self.timing.validate();
        ui.local(Reels::default, |state, ui| {
            if !self.value.is_finite() {
                *state = Reels::default();
                text("—").font_size(self.font).weight(self.weight).show(ui);
                return;
            }
            let formatted = format!("{:.*}", self.precision, self.value.abs());
            let (whole, fraction) = formatted.split_once('.').unwrap_or((&formatted, ""));
            let previous = state.previous.replace(self.value);
            let forward = previous.is_none_or(|v| self.value >= v);
            let mut cells = Vec::new();
            if self.value.is_sign_negative() {
                cells.push(b'-');
            }
            for (i, c) in whole.bytes().enumerate() {
                if self.grouping && i > 0 && (whole.len() - i).is_multiple_of(3) {
                    cells.push(b',');
                }
                cells.push(c);
            }
            let pivot = cells.len() as i32;
            if !fraction.is_empty() {
                cells.push(b'.');
                cells.extend(fraction.bytes());
            }
            let width = |c: u8| {
                if c.is_ascii_digit() || c == b'-' {
                    self.digit
                } else {
                    self.mark
                }
            };
            let left: f32 = cells[..pivot as usize].iter().copied().map(width).sum();
            let total: f32 = cells.iter().copied().map(width).sum();
            let now = ui.now();
            let reduced = ui.display_preferences().reduce_motion;
            for (i, &c) in cells.iter().enumerate() {
                let place = i as i32 - pivot;
                let digit = c.saturating_sub(b'0') as f32;
                state
                    .slots
                    .entry(place)
                    .or_insert_with(|| {
                        let start = if previous.is_none() { digit } else { 0. };
                        Reel {
                            glyph: c,
                            target: start,
                            value: ValueChannel::new(start, now),
                            alpha: ValueChannel::new(f32::from(previous.is_none()), now),
                        }
                    })
                    .glyph = c;
            }
            let mut moving = false;
            let mut fade = self.timing;
            if !fade.duration.is_zero() {
                fade.duration = (fade.duration / 2).max(std::time::Duration::from_nanos(1));
            }
            let label = String::from_utf8(cells.clone()).expect("formatted ASCII number");
            let origin = -state
                .slots
                .range(..0)
                .map(|(_, r)| width(r.glyph))
                .sum::<f32>();
            row()
                .named_semantics(plico_renderer::SemanticRole::Label, label)
                .size(total, self.height)
                .clip(true)
                .animate_layout(self.timing)
                .show(ui, |ui| {
                    row()
                        .inert(true)
                        .absolute(left, 0.)
                        .size(0., self.height)
                        .animate_layout(self.timing)
                        .show(ui, |ui| {
                            let mut x = origin;
                            for (&place, reel) in &mut state.slots {
                                if place == 0 {
                                    x = 0.;
                                }
                                let c = cells.get((place + pivot) as usize).copied();
                                let glyph = reel.glyph;
                                let w = width(glyph);
                                let (alpha, fading) =
                                    reel.alpha
                                        .sample(now, f32::from(c.is_some()), fade, reduced);
                                let digit = c.unwrap_or(b'0').saturating_sub(b'0') as f32;
                                let delta = if forward {
                                    (digit - reel.target).rem_euclid(10.)
                                } else {
                                    -(reel.target - digit).rem_euclid(10.)
                                };
                                reel.target += delta;
                                let (pos, rolling) =
                                    reel.value.sample(now, reel.target, self.timing, reduced);
                                moving |= rolling || fading;
                                column()
                                    .key(place)
                                    .absolute(x, 0.)
                                    .size(w, self.height)
                                    .clip(true)
                                    .show(ui, |ui| {
                                        if alpha > 0. {
                                            self.slot(ui, glyph, pos, alpha.clamp(0., 1.));
                                        }
                                    });
                                x += w;
                            }
                        });
                });
            if moving {
                ui.request_animation_frame();
            } else {
                state.slots.retain(|&k, reel| {
                    // Bound accumulated revolutions in long-running counters.
                    if reel.target.abs() >= 1000. {
                        reel.target = reel.target.rem_euclid(10.);
                        reel.value = ValueChannel::new(reel.target, now);
                    }
                    (0..cells.len() as i32).contains(&(k + pivot))
                });
            }
        });
    }

    fn slot(&self, ui: &mut Ui<'_>, glyph: u8, position: f32, opacity: f32) {
        let paint = |ui: &mut Ui<'_>, glyph: u8| {
            text(std::str::from_utf8(&[glyph]).unwrap())
                .wrap(false)
                .font_size(self.font)
                .weight(self.weight)
                .opacity(opacity)
                .show(ui);
        };
        if !glyph.is_ascii_digit() {
            paint(ui, glyph);
            return;
        }
        let index = position.floor() as i32;
        for step in 0..2 {
            let y = ((index + step) as f32 - position) * self.height;
            column()
                .key(step)
                .absolute(0., 0.)
                .width_full()
                .translate(0., y)
                .show(ui, |ui| {
                    paint(ui, b'0' + (index + step).rem_euclid(10) as u8);
                });
        }
    }
}
