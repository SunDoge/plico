//! Match normalized primitives and their data flow. IDs, result names and
//! the source of the artwork have no significance.
use resvg::usvg::{
    BlendMode,
    filter::{
        ColorInterpolation, ColorMatrixKind, CompositeOperator, Filter, Input, Kind, Primitive,
    },
};

use super::effect::{Composite, Effect};

impl Effect {
    pub(super) fn from_filter(filter: &Filter) -> Option<Self> {
        let parts = filter.primitives();
        // A primitive subregion can discard pixels between operations.
        if !matches!(parts.len(), 1 | 6 | 8) || parts.iter().any(|p| p.rect() != filter.rect()) {
            return None;
        }
        match parts {
            [primitive] => Self::single(primitive),
            _ => Self::edge(parts),
        }
    }

    fn single(p: &Primitive) -> Option<Self> {
        match p.kind() {
            Kind::DropShadow(shadow) if *shadow.input() == Input::SourceGraphic => {
                let c = shadow.color();
                Some(Self {
                    offset: [shadow.dx(), shadow.dy()],
                    sigma: [shadow.std_dev_x().get(), shadow.std_dev_y().get()],
                    composite: Composite::DropShadow {
                        rgba: [c.red, c.green, c.blue, shadow.opacity().to_u8()],
                        linear: p.color_interpolation() == ColorInterpolation::LinearRGB,
                    },
                })
            }
            Kind::GaussianBlur(blur) if *blur.input() == Input::SourceAlpha => Some(Self {
                offset: [0.; 2],
                sigma: [blur.std_dev_x().get(), blur.std_dev_y().get()],
                composite: Composite::Alpha,
            }),
            _ => None,
        }
    }

    fn edge(parts: &[Primitive]) -> Option<Self> {
        // A transparent background, when present, must have no side effects.
        // Distinct results make each reference below unambiguous.
        for (i, p) in parts.iter().enumerate() {
            if p.color_interpolation() != ColorInterpolation::SRGB
                || parts[..i].iter().any(|other| other.result() == p.result())
            {
                return None;
            }
        }
        let core = match parts {
            [background, core @ .., merge] if parts.len() == 8 => {
                let (Kind::Flood(flood), Kind::Blend(over)) = (background.kind(), merge.kind())
                else {
                    return None;
                };
                if flood.opacity().get() != 0.
                    || over.mode() != BlendMode::Normal
                    || *over.input1() != Input::SourceGraphic
                    || !reads(over.input2(), core.last()?)
                {
                    return None;
                }
                core
            }
            _ => parts,
        };
        let [hard, shift, blur, cut, color, blend] = core else {
            return None;
        };
        let [
            Kind::ColorMatrix(alpha),
            Kind::Offset(offset),
            Kind::GaussianBlur(gaussian),
            Kind::Composite(composite),
            Kind::ColorMatrix(tint),
            Kind::Blend(mix),
        ] = [hard, shift, blur, cut, color, blend].map(Primitive::kind)
        else {
            return None;
        };
        if !matches!(alpha.input(), Input::SourceAlpha | Input::SourceGraphic)
            || !reads(offset.input(), hard)
            || !reads(gaussian.input(), shift)
            || !reads(composite.input1(), blur)
            || !reads(composite.input2(), hard)
            || !reads(tint.input(), cut)
        {
            return None;
        }
        let shadow = match (composite.operator(), mix.mode(), parts.len()) {
            (CompositeOperator::Out, BlendMode::Normal, 8)
                if reads(mix.input1(), color) && reads(mix.input2(), &parts[0]) =>
            {
                true
            }
            (CompositeOperator::Out, BlendMode::Normal, 6)
                if *mix.input1() == Input::SourceGraphic && reads(mix.input2(), color) =>
            {
                true
            }
            (
                CompositeOperator::Arithmetic {
                    k1: 0.,
                    k2: -1.,
                    k3: 1.,
                    k4: 0.,
                },
                BlendMode::Overlay,
                6,
            ) if reads(mix.input1(), color) && *mix.input2() == Input::SourceGraphic => false,
            _ => return None,
        };
        let composite = colorize(alpha.kind(), tint.kind(), shadow)?;
        Some(Self {
            offset: [offset.dx(), offset.dy()],
            sigma: [gaussian.std_dev_x().get(), gaussian.std_dev_y().get()],
            composite,
        })
    }
}

fn colorize(alpha: &ColorMatrixKind, tint: &ColorMatrixKind, shadow: bool) -> Option<Composite> {
    let (ColorMatrixKind::Matrix(a), ColorMatrixKind::Matrix(t)) = (alpha, tint) else {
        return None;
    };
    // The first matrix only multiplies coverage. The second emits a
    // constant tint with alpha proportional to the composite's output.
    let gain = a[18] as u8;
    if gain == 0
        || a[18] != f32::from(gain)
        || a.iter().enumerate().any(|(i, v)| i != 18 && *v != 0.)
        || t.iter().enumerate().any(|(i, v)| match i {
            4 | 9 | 14 | 18 => !(0. ..=1.).contains(v),
            _ => *v != 0.,
        })
    {
        return None;
    }
    Some(Composite::Edge {
        shadow,
        gain,
        tint: [4, 9, 14].map(|i| (t[i] * 255.) as u8),
        opacity: t[18],
    })
}

fn reads(input: &Input, source: &Primitive) -> bool {
    matches!(input, Input::Reference(name) if name == source.result())
}
