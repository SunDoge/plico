//! Single-line numeric content transitions. Source: MyGO ui/content.go,
//! revision 2b2ff53d (MIT), see licenses/MyGo-MIT.txt.

use std::{cell::RefCell, sync::Arc};

use crate::widget::prelude::*;

use plico::{Animation, SpringOptions, ValueChannel};
use plico_renderer::TextContext;

use plico_renderer::text::ShapedParagraph as Layout;

struct Replacement {
    previous: Arc<str>,
    channel: ValueChannel,
    down: bool,
    animation: Animation,
    travel: f32,
    digits: Vec<DigitRoll>,
    sampled: Option<f32>,
}

struct DigitRoll {
    byte: usize,
    channel: ValueChannel,
    progress: f32,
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

/// A single-line numeric content transition with stable surrounding characters.
#[must_use = "call .show(ui) to render"]
pub struct NumericText<'a> {
    value: &'a str,
    down: bool,
    animation: Animation,
    size: Option<f32>,
    color: Color,
    weight: u16,
    travel: f32,
    stagger: Duration,
    sampled: Option<(&'a str, f32)>,
    now: Duration,
}

impl<'a> NumericText<'a> {
    plico::builder_setters! {
        font_size(size: f32) => size = Some(size);
        /// Resolve the given color against the current theme.
        color(color: Color);
        weight(weight: u16);
        animation(animation: Animation);
        /// Roll changed ASCII digits from left to right with this delay between
        /// them. Unchanged separators stay still. Other changes roll as one group.
        stagger_digits(delay: Duration) => stagger = delay;
    }

    /// Set the distance traveled by changing characters, as a fraction of line height.
    pub fn travel(mut self, line_heights: f32) -> Self {
        if line_heights.is_finite() {
            self.travel = line_heights.clamp(0., 1.);
        }
        self
    }

    /// Show an explicit pose on a caller-owned timeline. Progress is already
    /// eased. The pose can be rendered on the first frame or sought backwards.
    /// Time-based animation and per-digit delays apply only to automatic rolls.
    pub fn at_progress(mut self, previous: &'a str, progress: f32) -> Self {
        self.sampled = Some((
            previous,
            if progress.is_finite() {
                progress.clamp(0., 1.)
            } else {
                1.
            },
        ));
        self
    }

    pub fn show(mut self, ui: &mut Ui<'_>) {
        self.animation.validate();
        self.now = ui.now();
        ui.widget(self);
    }
}

leaf_component!(NumericText<'_> => ());

/// Animate changed characters. Assistive technology reads the target value
/// throughout the transition. Use `down` to roll the changed part downwards.
pub fn numeric_text(value: &str, down: bool) -> NumericText<'_> {
    NumericText {
        value,
        down,
        animation: Animation::spring(SpringOptions::CONTENT_REPLACEMENT),
        size: None,
        color: Color::Foreground,
        weight: 400,
        travel: 0.6,
        stagger: Duration::ZERO,
        sampled: None,
        now: Duration::ZERO,
    }
}

pub struct NumericTextWidget {
    value: Arc<str>,
    size: Option<f32>,
    color: Color,
    weight: u16,
    replacement: RefCell<Option<Replacement>>,
}

impl NumericTextWidget {
    fn shape(&self, text: &mut TextContext, value: Arc<str>, size: f32, color: [u8; 4]) -> Layout {
        text.layout_label(value, size, f32::from(self.weight), color, None, false)
    }

    fn size_and_color(&self, theme: &Theme) -> (f32, [u8; 4]) {
        (
            self.size
                .unwrap_or_else(|| f32::from(theme.metrics.font_size)),
            theme.resolve_rgba(self.color).to_be_bytes(),
        )
    }
}

impl Widget for NumericTextWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (size, color) = self.size_and_color(cx.theme());
        let layout = self.shape(cx.text(), Arc::clone(&self.value), size, color);
        constraints.constrain(Size::new(layout.width().ceil(), layout.height().ceil()))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let (size, color) = self.size_and_color(cx.theme());
        let current = self.shape(cx.text(), Arc::clone(&self.value), size, color);
        let current_scene = current.scene(cx.text());
        let mut replacement = self.replacement.borrow_mut();
        let Some(flight) = replacement.as_mut() else {
            scene.append_cached_scene((*current_scene).clone(), Affine::IDENTITY);
            return;
        };
        if !flight.digits.is_empty() && !cx.display_preferences().reduce_motion {
            let old = self.shape(cx.text(), Arc::clone(&flight.previous), size, color);
            if old.is_single_line() && current.is_single_line() {
                let old_scene = old.scene(cx.text());
                if flight.paint_digits(
                    scene,
                    (&old, &old_scene),
                    (&current, &current_scene),
                    cx.now(),
                ) {
                    cx.repaint_next_frame();
                } else {
                    *replacement = None;
                    scene.append_cached_scene((*current_scene).clone(), Affine::IDENTITY);
                }
                return;
            }
        }
        let progress = if let Some(position) = flight.sampled {
            position
        } else {
            // With reduced motion the branch below uses this channel for
            // opacity alone. Keep its clock running while suppressing travel.
            let timing = Animation {
                non_motion: true,
                ..flight.animation
            };
            let (progress, moving) = cx.sample_animation(&mut flight.channel, 1., timing);
            if !moving {
                *replacement = None;
                scene.append_cached_scene((*current_scene).clone(), Affine::IDENTITY);
                return;
            }
            progress
        };
        let old = self.shape(cx.text(), Arc::clone(&flight.previous), size, color);
        let old_scene = old.scene(cx.text());
        let k = f64::from(progress.clamp(0., 1.));
        let height = f64::from(current.height().max(old.height()));
        let left = -height;
        let right = f64::from(current.width().max(old.width())) + height;
        let band = |x0, x1| Rect::new(x0, -height, x1, height * 2.);
        if cx.display_preferences().reduce_motion
            || !current.is_single_line()
            || !old.is_single_line()
        {
            paint_band(scene, &old_scene, band(left, right), (0., 0.), 1. - k);
            paint_band(scene, &current_scene, band(left, right), (0., 0.), k);
            return;
        }
        let (prefix, suffix) = common_ends(&flight.previous, &self.value);
        let old_start = caret_x(&old, prefix);
        let new_start = caret_x(&current, prefix);
        let old_end = caret_x(&old, flight.previous.len() - suffix);
        let new_end = caret_x(&current, self.value.len() - suffix);
        let suffix_offset = (old_end - new_end) * (1. - k);
        let travel =
            f64::from(current.height() * flight.travel) * if flight.down { -1. } else { 1. };
        if prefix > 0 {
            paint_band(scene, &current_scene, band(left, new_start), (0., 0.), 1.);
        }
        if suffix > 0 {
            paint_band(
                scene,
                &current_scene,
                band(new_end + suffix_offset, right),
                (suffix_offset, 0.),
                1.,
            );
        }
        paint_band(
            scene,
            &old_scene,
            band(old_start, old_end),
            (0., -travel * k),
            1. - k,
        );
        paint_band(
            scene,
            &current_scene,
            band(new_start, new_end + suffix_offset),
            (0., travel * (1. - k)),
            k,
        );
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Label;
        node.label = Some(self.value.to_string());
    }
}

impl Replacement {
    fn paint_digits(
        &mut self,
        scene: &mut Scene,
        (old, old_scene): (&Layout, &Scene),
        (new, new_scene): (&Layout, &Scene),
        now: Duration,
    ) -> bool {
        let mut moving = false;
        for digit in &mut self.digits {
            let (progress, active) = digit.channel.sample(now, 1., self.animation, false);
            digit.progress = progress.clamp(0., 1.);
            moving |= active;
        }
        if !moving {
            return false;
        }
        let height = f64::from(old.height().max(new.height()));
        let travel = height * f64::from(self.travel) * if self.down { -1. } else { 1. };
        let band = |start, end| Rect::new(start, -height, end, height * 2.);
        let mut left = -height;
        for digit in &self.digits {
            let progress = f64::from(digit.progress);
            let old_start = caret_x(old, digit.byte);
            let old_end = caret_x(old, digit.byte + 1);
            let start = caret_x(new, digit.byte);
            let end = caret_x(new, digit.byte + 1);
            paint_band(scene, new_scene, band(left, start), (0., 0.), 1.);
            paint_band(
                scene,
                old_scene,
                band(start, start + old_end - old_start),
                (start - old_start, -travel * progress),
                1. - progress,
            );
            paint_band(
                scene,
                new_scene,
                band(start, end),
                (0., travel * (1. - progress)),
                progress,
            );
            left = end;
        }
        paint_band(
            scene,
            new_scene,
            band(left, f64::from(new.width()) + height),
            (0., 0.),
            1.,
        );
        true
    }
}

fn staggered_digits(
    old: &str,
    new: &str,
    now: Duration,
    mut animation: Animation,
    delay: Duration,
) -> Vec<DigitRoll> {
    if delay.is_zero() || old.len() != new.len() || !old.is_ascii() || !new.is_ascii() {
        return Vec::new();
    }
    let mut digits = Vec::new();
    for (byte, (old, new)) in old.bytes().zip(new.bytes()).enumerate() {
        if old == new {
            continue;
        }
        if !old.is_ascii_digit() || !new.is_ascii_digit() {
            return Vec::new();
        }
        let mut channel = ValueChannel::new(0.);
        channel.sample(now, 1., animation, false);
        digits.push(DigitRoll {
            byte,
            channel,
            progress: 0.,
        });
        animation.delay = animation.delay.saturating_add(delay);
    }
    digits
}

fn caret_x(layout: &Layout, byte: usize) -> f64 {
    layout.caret_x(byte)
}

fn paint_band(scene: &mut Scene, text: &Scene, clip: Rect, offset: (f64, f64), alpha: f64) {
    if clip.width() <= 0. || alpha <= 0. {
        return;
    }
    if alpha == 1. {
        scene.push_clip(&clip);
    } else {
        scene.push_clipped_layer(alpha as f32, &clip);
    }
    scene.append_cached_scene(text.clone(), Affine::translate(offset));
    scene.pop_layer();
}

impl WidgetSpec for NumericText<'_> {
    type Widget = NumericTextWidget;
    type Response = ();

    fn mount(self) -> (NumericTextWidget, ()) {
        (
            NumericTextWidget {
                value: Arc::from(self.value),
                size: self.size,
                color: self.color,
                weight: self.weight,
                replacement: RefCell::new(
                    self.sampled.and_then(|(previous, progress)| {
                        self.sampled_replacement(previous, progress)
                    }),
                ),
            },
            (),
        )
    }

    fn update(self, widget: &mut NumericTextWidget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        let old = (widget.value.as_ref() != self.value)
            .then(|| std::mem::replace(&mut widget.value, Arc::from(self.value)));
        dirty |= DirtyFlags::ALL.only_if(old.is_some());
        let slot = widget.replacement.get_mut();
        if let Some((previous, progress)) = self.sampled {
            if let Some(roll) = slot.as_mut().filter(|roll| {
                roll.sampled.is_some()
                    && roll.previous.as_ref() == previous
                    && progress < 1.
                    && previous != self.value
            }) {
                if roll.sampled != Some(progress)
                    || roll.down != self.down
                    || roll.travel != self.travel
                {
                    roll.sampled = Some(progress);
                    roll.down = self.down;
                    roll.travel = self.travel;
                    dirty |= DirtyFlags::PAINT;
                }
            } else {
                let next = self.sampled_replacement(previous, progress);
                if slot.is_some() || next.is_some() {
                    *slot = next;
                    dirty |= DirtyFlags::PAINT;
                }
            }
        } else if let Some(previous) = old {
            let mut channel = ValueChannel::new(0.);
            channel.sample(self.now, 1., self.animation, false);
            let digits = staggered_digits(
                &previous,
                self.value,
                self.now,
                self.animation,
                self.stagger,
            );
            *slot = Some(Replacement {
                previous,
                channel,
                down: self.down,
                animation: self.animation,
                travel: self.travel,
                digits,
                sampled: None,
            });
        } else if slot.as_ref().is_some_and(|roll| roll.sampled.is_some()) {
            *slot = None;
            dirty |= DirtyFlags::PAINT;
        }
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => size, weight);
        dirty |= update_fields!(widget, self, PAINT => color);
        (dirty, ())
    }
}

impl NumericText<'_> {
    fn sampled_replacement(&self, previous: &str, progress: f32) -> Option<Replacement> {
        (progress < 1. && previous != self.value).then(|| Replacement {
            previous: Arc::from(previous),
            channel: ValueChannel::new(0.),
            down: self.down,
            animation: self.animation,
            travel: self.travel,
            digits: Vec::new(),
            sampled: Some(progress),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::Easing;

    #[test]
    fn reduced_motion_crossfades_without_rolling_or_rescheduling_after_settle() {
        let mut tester = crate::TreeTester::render_with((180., 60.), "120 ms", |value, ui| {
            numeric_text(value, false)
                .animation(Animation::tween(Duration::from_millis(200), Easing::Linear))
                .show(ui);
        });
        tester.set_reduced_motion(true);
        tester.set_model("130 ms");
        tester.advance(Duration::from_millis(100));
        let alphas = tester.scene.collect_commands(|command| match command {
            plico_renderer::PaintCommand::PushLayer { alpha, .. } if *alpha < 1. => Some(*alpha),
            _ => None,
        });
        assert_eq!(alphas, [0.5, 0.5]);
        assert_eq!(tester.source.tree.last_layout_runs(), 0);
        assert!(tester.frame_pending());
        tester.advance(Duration::from_millis(100));
        assert!(!tester.frame_pending());
    }

    #[test]
    fn explicit_roll_is_seekable_without_replaying_the_previous_value() {
        struct Counter(f32);
        impl crate::TreeView for Counter {
            #[rustfmt::skip]
            fn show(&mut self, ui: &mut Ui<'_>) {
                numeric_text("10°", false).at_progress("9°", self.0).show(ui);
            }
        }
        let mut tester = crate::TreeTester::new(Counter(0.3));
        let middle = tester.scene.flattened();
        assert!(
            !tester.frame_pending(),
            "a sampled roll needs no internal clock"
        );
        tester.update(|view| view.0 = 1.);
        assert!(tester.scene.flattened() != middle);
        tester.update(|view| view.0 = 0.3);
        assert!(
            tester.scene.flattened() == middle,
            "seeking back must reproduce the first frame"
        );
    }

    #[test]
    fn arrival_digits_roll_in_order_and_leave_separators_still() {
        let animation = Animation::tween(Duration::from_millis(100), Easing::Linear);
        let mut rolls = staggered_digits(
            "8:56 AM",
            "9:29 AM",
            Duration::ZERO,
            animation,
            Duration::from_millis(27),
        );
        assert_eq!(
            rolls.iter().map(|roll| roll.byte).collect::<Vec<_>>(),
            [0, 2, 3]
        );
        let progress = |roll: &mut DigitRoll| {
            roll.channel
                .sample(Duration::from_millis(40), 1., animation, false)
                .0
        };
        assert!((progress(&mut rolls[0]) - 0.40).abs() < 0.0001);
        assert!((progress(&mut rolls[1]) - 0.13).abs() < 0.0001);
        assert_eq!(progress(&mut rolls[2]), 0.);
    }
}
