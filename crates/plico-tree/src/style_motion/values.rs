//! Per-property channels for interrupted styles, following MyGO ui/transition.go
//! at e577a4d7 (MIT), see licenses/MyGo-MIT.txt.

use std::time::Duration;

use plico::{Animation, ValueChannel};

use crate::{
    Color, Edges, Length, Theme,
    style::{BoxStyle, resolve_color},
};

pub(super) enum Property {
    Number(f32, f32),
    Color(f32, f32),
    Discrete,
}

impl Property {
    fn endpoints(&self) -> Option<(f32, f32)> {
        match *self {
            Self::Number(start, end) | Self::Color(start, end) => Some((start, end)),
            Self::Discrete => None,
        }
    }

    pub(super) fn interpolate(&self, amount: f32) -> f32 {
        let Some((start, end)) = self.endpoints() else {
            return 0.;
        };
        let amount = if matches!(self, Self::Color(..)) {
            amount.clamp(0., 1.)
        } else {
            amount
        };
        start + (end - start) * amount
    }
}

pub(super) fn mix(
    from: BoxStyle,
    to: BoxStyle,
    reversed: bool,
    theme: &Theme,
    sample: impl FnMut(Property) -> f32,
) -> BoxStyle {
    let target = if reversed { from } else { to };
    let mut mix = Mixer { sample, reversed };
    BoxStyle {
        width: mix.extent(from.width, to.width),
        height: mix.extent(from.height, to.height),
        min_width: mix.extent(from.min_width, to.min_width),
        min_height: mix.extent(from.min_height, to.min_height),
        max_width: mix.extent(from.max_width, to.max_width),
        max_height: mix.extent(from.max_height, to.max_height),
        inset_left: mix.extent(from.inset_left, to.inset_left),
        inset_right: mix.extent(from.inset_right, to.inset_right),
        inset_top: mix.extent(from.inset_top, to.inset_top),
        inset_bottom: mix.extent(from.inset_bottom, to.inset_bottom),
        padding: Edges::new(
            mix.number(from.padding.top, to.padding.top),
            mix.number(from.padding.right, to.padding.right),
            mix.number(from.padding.bottom, to.padding.bottom),
            mix.number(from.padding.left, to.padding.left),
        ),
        margin: Edges::new(
            mix.extent(from.margin.top, to.margin.top),
            mix.extent(from.margin.right, to.margin.right),
            mix.extent(from.margin.bottom, to.margin.bottom),
            mix.extent(from.margin.left, to.margin.left),
        ),
        gap: mix.number(from.gap, to.gap),
        aspect_ratio: match (from.aspect_ratio, to.aspect_ratio) {
            (Some(start), Some(end)) => Some(mix.number(start, end).max(f32::MIN_POSITIVE)),
            _ => {
                mix.skip();
                target.aspect_ratio
            }
        },
        border_width: mix.number(from.border_width, to.border_width).max(0.),
        radius: mix.number(from.radius, to.radius).max(0.),
        corner_smoothing: mix
            .number(from.corner_smoothing, to.corner_smoothing)
            .clamp(0., 1.),
        opacity: mix.number(from.opacity, to.opacity).clamp(0., 1.),
        background: mix.color(from.background, to.background, theme),
        border_color: mix.color(from.border_color, to.border_color, theme),
        ..target
    }
}

struct Mixer<F> {
    sample: F,
    reversed: bool,
}

impl<F: FnMut(Property) -> f32> Mixer<F> {
    fn number(&mut self, from: f32, to: f32) -> f32 {
        (self.sample)(Property::Number(from, to))
    }

    fn skip(&mut self) {
        (self.sample)(Property::Discrete);
    }

    fn extent(&mut self, from: Length, to: Length) -> Length {
        match (from, to) {
            (Length::Px(start), Length::Px(end)) => Length::Px(self.number(start, end)),
            (Length::Percent(start), Length::Percent(end)) => {
                Length::Percent(self.number(start, end))
            }
            _ => {
                self.skip();
                if self.reversed { from } else { to }
            }
        }
    }

    fn color(&mut self, from: Option<Color>, to: Option<Color>, theme: &Theme) -> Option<Color> {
        let (Some(from_value), Some(to_value)) = (from, to) else {
            for _ in 0..4 {
                self.skip();
            }
            return if self.reversed { from } else { to };
        };
        let start = resolve_color(theme, from_value).premultiply();
        let end = resolve_color(theme, to_value).premultiply();
        let values = std::array::from_fn(|i| {
            (self.sample)(Property::Color(start.components[i], end.components[i]))
        });
        if values == start.components {
            return from;
        }
        if values == end.components {
            return to;
        }
        let alpha = values[3].clamp(0., 1.);
        let color = peniko::color::PremulColor::<peniko::color::Srgb>::new([
            values[0].clamp(0., alpha),
            values[1].clamp(0., alpha),
            values[2].clamp(0., alpha),
            alpha,
        ]);
        let [r, g, b, a] = color.un_premultiply().to_rgba8().to_u8_array();
        Some(Color::rgba(r, g, b, a))
    }
}

#[derive(Default)]
pub(super) struct PropertyFlight {
    channels: Vec<Channel>,
}

struct Channel {
    slot: usize,
    value: ValueChannel,
    // Establish the rest tolerance when the property changes target.
    animation: Animation,
}

impl PropertyFlight {
    pub(super) fn from_curve(
        from: BoxStyle,
        to: BoxStyle,
        theme: &Theme,
        progress: ValueChannel,
        position: f32,
    ) -> Self {
        let mut flight = Self::default();
        visit(from, to, theme, |slot, property| {
            if let Some((start, end)) = property.endpoints()
                && start != end
                && !(matches!(property, Property::Color(..)) && !(0. ..=1.).contains(&position))
            {
                flight.channels.push(Channel {
                    slot,
                    value: progress.map_range(start, end),
                    animation: Animation::SMOOTH,
                });
            }
            0.
        });
        flight
    }

    pub(super) fn retarget(
        &mut self,
        current: BoxStyle,
        target: BoxStyle,
        now: Duration,
        theme: &Theme,
        animation: Animation,
    ) -> (BoxStyle, bool) {
        let precision = animation.spring.physics().precision;
        let mut previous = std::mem::take(&mut self.channels).into_iter().peekable();
        let style = visit(current, target, theme, |slot, pair| {
            let previous = previous.next_if(|channel| channel.slot == slot);
            let Some((start, end)) = pair.endpoints() else {
                return 0.;
            };
            if previous.is_none() && start == end {
                return end;
            }
            let mut value = previous.map_or_else(|| ValueChannel::new(start, now), |ch| ch.value);
            let mut animation = animation;
            let span = f64::from((end - start).abs()).max(0.01);
            animation.spring.precision = precision * span;
            animation.spring.velocity *= end - start;
            let (position, active) = value.sample(now, end, animation, false);
            if active {
                self.channels.push(Channel {
                    slot,
                    value,
                    animation,
                });
            }
            position
        });
        if self.channels.is_empty() {
            (target, false)
        } else {
            (style, true)
        }
    }

    pub(super) fn sample(
        &mut self,
        from: BoxStyle,
        target: BoxStyle,
        now: Duration,
        theme: &Theme,
        reduced: bool,
    ) -> (BoxStyle, bool) {
        if reduced {
            self.channels.clear();
            return (target, false);
        }
        let mut channels = self.channels.iter_mut().peekable();
        let mut active = false;
        let style = visit(from, target, theme, |slot, pair| {
            let channel = channels.next_if(|channel| channel.slot == slot);
            let Some((_, end)) = pair.endpoints() else {
                return 0.;
            };
            let Some(channel) = channel else {
                return end;
            };
            let (position, moving) = channel.value.sample(now, end, channel.animation, false);
            active |= moving;
            position
        });
        if active {
            (style, true)
        } else {
            (target, false)
        }
    }
}

fn visit(
    from: BoxStyle,
    to: BoxStyle,
    theme: &Theme,
    mut sample: impl FnMut(usize, Property) -> f32,
) -> BoxStyle {
    let mut slot = 0;
    mix(from, to, false, theme, |pair| {
        let value = sample(slot, pair);
        slot += 1;
        value
    })
}

pub(crate) fn mix_color(
    from: Option<Color>,
    to: Option<Color>,
    amount: f32,
    theme: &Theme,
) -> Option<Color> {
    if from == to || amount == 0. {
        return from;
    }
    if amount == 1. {
        return to;
    }
    let clear = Color::rgba(0, 0, 0, 0);
    Mixer {
        sample: |p: Property| p.interpolate(amount),
        reversed: false,
    }
    .color(from.or(Some(clear)), to.or(Some(clear)), theme)
}
