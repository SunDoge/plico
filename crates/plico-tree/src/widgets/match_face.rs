//! Paint-only surface handoff following MyGO ui/match.go (492277acc).
use super::{
    FlexWidget,
    panel_glass::{GlassProgram, PanelGlass, paint_panel},
};
use crate::{BoxStyle, Color, LiquidGlass, PaintCx, Scene, Theme};
use plico::{Animation, ValueChannel};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
struct Surface {
    material: Option<LiquidGlass>,
    background: Option<Color>,
}

#[derive(Clone, Copy, PartialEq)]
struct Blend {
    bottom: Surface,
    top: Surface,
    amount: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MatchFace {
    blend: Option<Blend>,
    program: Option<GlassProgram>,
    radius: f32,
    smoothing: f32,
    background: Option<Color>,
    border: Option<Color>,
    width: f32,
    material: Option<LiquidGlass>,
}

impl From<&FlexWidget> for MatchFace {
    fn from(flex: &FlexWidget) -> Self {
        let s = flex.box_style();
        Self {
            blend: None,
            program: flex.glass.as_ref().map(|glass| glass.program),
            radius: s.radius,
            smoothing: s.corner_smoothing,
            background: s.background,
            border: s.border_color,
            width: s.border_width,
            material: s.material,
        }
    }
}

pub(crate) struct FaceFlight {
    from: MatchFace,
    pub(crate) current: MatchFace,
    timing: Animation,
    channel: ValueChannel,
    glass: Option<Box<PanelGlass>>,
}

impl FaceFlight {
    pub(crate) fn new(from: MatchFace, timing: Animation, now: Duration) -> Self {
        Self {
            from,
            current: from,
            timing,
            channel: ValueChannel::new(0., now),
            glass: None,
        }
    }

    pub(crate) fn sample(&mut self, now: Duration, theme: &Theme, to: MatchFace) -> bool {
        let (t, moving) = self.channel.sample(now, 1., self.timing, false);
        let t = t.clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let a = self.from;
        let color =
            |a: Option<Color>, b: Option<Color>| crate::style_motion::mix_color(a, b, t, theme);
        let surface = |face: MatchFace| Surface {
            material: face.material,
            background: face.background,
        };
        let target = surface(to);
        let kind = |m: Option<LiquidGlass>| m.map(|g| (g.style, g.enabled));
        // Keep layer order across reversals: source-over is not commutative.
        let blend = match a.blend {
            Some(b) if b.bottom == target || b.top == target => Some(Blend {
                amount: mix(b.amount, f32::from(b.top == target)),
                ..b
            }),
            _ if kind(a.material) != kind(to.material) => Some(Blend {
                bottom: surface(a),
                top: target,
                amount: t,
            }),
            _ => None,
        };
        // An interrupted flight may still show glass after its source has unmounted.
        let program = to.program.or(a.program);
        if let Some(b) = blend {
            let other = if b.bottom == target { b.top } else { b.bottom };
            PanelGlass::update(
                &mut self.glass,
                program.filter(|_| other.material.is_some_and(|m| m.enabled)),
            );
        }
        self.current = MatchFace {
            blend,
            program,
            radius: mix(a.radius, to.radius),
            smoothing: mix(a.smoothing, to.smoothing),
            background: color(a.background, to.background),
            border: color(a.border, to.border),
            width: mix(a.width, to.width),
            material: match (a.material, to.material) {
                (Some(x), Some(y)) if x.style == y.style && x.enabled == y.enabled => {
                    Some(LiquidGlass {
                        clarity: mix(x.clarity, y.clarity),
                        frost: mix(x.frost, y.frost),
                        tint: color(Some(x.tint), Some(y.tint)).unwrap(),
                        tint_opacity: mix(x.tint_opacity, y.tint_opacity),
                        refraction: mix(x.refraction, y.refraction),
                        saturation: mix(x.saturation, y.saturation),
                        rim: mix(x.rim, y.rim),
                        bevel: mix(x.bevel, y.bevel),
                        ..y
                    })
                }
                _ if t < 0.5 => a.material,
                _ => to.material,
            },
        };
        moving
    }
}

pub(super) fn paint(
    panel: Option<&PanelGlass>,
    mut style: BoxStyle,
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
) -> BoxStyle {
    let id = cx.node_id;
    let Some(track) = cx.tree.matches.faces.remove(&id) else {
        paint_panel(panel, style, cx, scene);
        return style;
    };
    let face = track.current;
    style.radius = face.radius;
    style.corner_smoothing = face.smoothing;
    style.border_width = face.width;
    style.border_color = face.border;
    if let Some(blend) = face.blend {
        // Different shader programs cannot share uniforms. Children are
        // painted once under the interpolated clip.
        for (alpha, surface) in [(1. - blend.amount, blend.bottom), (blend.amount, blend.top)] {
            if alpha <= 0. {
                continue;
            }
            let glass = if surface.material == style.material {
                panel
            } else {
                track.glass.as_deref()
            };
            if alpha < 1. {
                scene.push_opacity_layer(alpha);
            }
            paint_panel(
                glass,
                BoxStyle {
                    material: surface.material,
                    background: surface.background,
                    ..style
                },
                cx,
                scene,
            );
            if alpha < 1. {
                scene.pop_layer();
            }
        }
    } else {
        style.background = face.background;
        style.material = face.material;
        paint_panel(panel, style, cx, scene);
    }
    cx.tree.matches.faces.insert(id, track);
    style
}
