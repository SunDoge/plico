//! Place-value reels. Keep individual glyphs at their resting font size;
//! only their presentation moves, including when the decimal point shifts.
use crate::{
    BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Scene, Size, Ui, Widget, WidgetSpec,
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

#[derive(Clone, Copy)]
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
    plico::builder_setters! {
        precision(digits: usize) => precision = digits.min(16);
        grouping(enabled: bool);
        weight(weight: u16);
        animation(timing: Animation) => timing = timing;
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
                                let (_, fading) =
                                    reel.alpha
                                        .sample(now, f32::from(c.is_some()), fade, reduced);
                                let digit = c.unwrap_or(b'0').saturating_sub(b'0') as f32;
                                let delta = if forward {
                                    (digit - reel.target).rem_euclid(10.)
                                } else {
                                    -(reel.target - digit).rem_euclid(10.)
                                };
                                reel.target += delta;
                                let (_, rolling) =
                                    reel.value.sample(now, reel.target, self.timing, reduced);
                                moving |= rolling || fading;
                                column()
                                    .key(place)
                                    .absolute(x, 0.)
                                    .size(w, self.height)
                                    .clip(true)
                                    .show(ui, |ui| {
                                        ui.widget(ReelFace {
                                            channels: std::cell::Cell::new(*reel),
                                            visible: c.is_some(),
                                            timing: self.timing,
                                            fade,
                                            font: self.font,
                                            weight: self.weight,
                                            size: Size::new(w, self.height),
                                        });
                                    });
                                x += w;
                            }
                        });
                });
            if !moving {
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
}

// The declaration owns retargeting. Each visible reel advances its own copy
// from that timestamp, without changing any child geometry or semantics.
struct ReelFace {
    channels: std::cell::Cell<Reel>,
    visible: bool,
    timing: Animation,
    fade: Animation,
    font: f32,
    weight: u16,
    size: Size,
}

impl WidgetSpec for ReelFace {
    crate::widget::mount_self!();

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let previous = widget.channels.get();
        let next = self.channels.get();
        let mut dirty = DirtyFlags::empty();
        if widget.size != self.size {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if previous.glyph != next.glyph
            || previous.target != next.target
            || self.visible != widget.visible
            || self.font != widget.font
            || self.weight != widget.weight
            || self.timing != widget.timing
        {
            dirty |= DirtyFlags::PAINT;
        }
        *widget = self;
        (dirty, ())
    }
}

impl Widget for ReelFace {
    crate::impl_widget_any!();

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(self.size)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut reel = self.channels.get();
        let (alpha, _) = cx.sample_animation(&mut reel.alpha, f32::from(self.visible), self.fade);
        let (pos, _) = cx.sample_animation(&mut reel.value, reel.target, self.timing);
        self.channels.set(reel);
        if alpha <= 0. {
            return;
        }
        let color = plico_renderer::text::brush_for_color(crate::style::resolve_color(
            cx.theme(),
            crate::Color::Foreground,
        ));
        let rect = cx.rect();
        if alpha < 1. {
            scene.push_clipped_layer(alpha, &rect);
        }
        let mut draw = |glyph: u8, y: f32| {
            let label = std::str::from_utf8(&[glyph]).unwrap().into();
            let layout = cx.text().layout_label(
                label,
                self.font,
                f32::from(self.weight),
                color,
                None,
                false,
            );
            let text = layout.scene(cx.text());
            scene.append_cached_scene(
                (*text).clone(),
                kurbo::Affine::translate((0., f64::from(y))),
            );
        };
        if reel.glyph.is_ascii_digit() {
            let index = pos.floor() as i32;
            for step in 0..2 {
                let y = ((index + step) as f32 - pos) * self.size.height;
                if y.abs() < self.size.height {
                    draw(b'0' + (index + step).rem_euclid(10) as u8, y);
                }
            }
        } else {
            draw(reel.glyph, 0.);
        }
        if alpha < 1. {
            scene.pop_layer();
        }
    }
}
