//! Numeric and sRGB keyframes from MyGO plugins/render/frame.go.
use plico::{Color, Easing, Theme};

/// Easing within one keyframe segment. Accepts Plico easing curves and closures.
pub trait Curve {
    fn evaluate(&self, progress: f64) -> f64;
}
impl Curve for Easing {
    fn evaluate(&self, p: f64) -> f64 {
        self.sample(p)
    }
}
impl<F: Fn(f64) -> f64> Curve for F {
    fn evaluate(&self, p: f64) -> f64 {
        self(p)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Extrapolate {
    #[default]
    Clamp,
    Extend,
    Identity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interpolation<C = Easing> {
    pub easing: C,
    pub left: Extrapolate,
    pub right: Extrapolate,
}

impl Default for Interpolation {
    fn default() -> Self {
        Self {
            easing: Easing::Linear,
            left: Extrapolate::Clamp,
            right: Extrapolate::Clamp,
        }
    }
}

impl<C> Interpolation<C> {
    pub fn with_easing<E: Curve>(self, easing: E) -> Interpolation<E> {
        Interpolation {
            left: self.left,
            right: self.right,
            easing,
        }
    }
}

pub fn interpolate(
    x: f64,
    input: &[f64],
    output: &[f64],
    options: Interpolation<impl Curve>,
) -> f64 {
    interpolate_values(x, input, output.len(), |i| output[i], options)
}

/// Blend straight-alpha sRGB colors, resolving theme tokens before mixing.
/// Colors clamp to their endpoints regardless of numeric extrapolation options.
pub fn interpolate_color(
    theme: Theme,
    x: f64,
    input: &[f64],
    output: &[Color],
    options: Interpolation<impl Curve>,
) -> Color {
    let progress = interpolate_values(
        x,
        input,
        output.len(),
        |i| i as f64,
        Interpolation {
            easing: options.easing,
            left: Extrapolate::Clamp,
            right: Extrapolate::Clamp,
        },
    );
    let index = (progress as usize).min(output.len() - 2);
    theme.blend(
        output[index],
        output[index + 1],
        (progress - index as f64) as f32,
    )
}

fn interpolate_values(
    x: f64,
    input: &[f64],
    output_len: usize,
    value: impl Fn(usize) -> f64,
    options: Interpolation<impl Curve>,
) -> f64 {
    assert!(
        input.len() >= 2 && input.len() == output_len,
        "interpolate needs equal input and output slices with at least two values"
    );
    assert!(
        input.windows(2).all(|w| w[1] > w[0]),
        "interpolation input values must increase"
    );
    let last = input.len() - 1;
    let outside = if x < input[0] {
        Some((0, options.left))
    } else if x > input[last] {
        Some((last, options.right))
    } else {
        None
    };
    if let Some((end, extrapolate)) = outside {
        match extrapolate {
            Extrapolate::Clamp => return value(end),
            Extrapolate::Identity => return x,
            Extrapolate::Extend => {}
        }
    }
    let i = input[1..last].partition_point(|&at| x > at);
    let mut t = (x - input[i]) / (input[i + 1] - input[i]);
    if (0. ..=1.).contains(&t) {
        t = options.easing.evaluate(t);
    }
    value(i) + t * (value(i + 1) - value(i))
}
