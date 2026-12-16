use std::time::Duration;

use kurbo::{Affine, Rect};
use peniko::BlendMode;
use plico::{
    Elevation, LiquidGlass,
    materials::{GlassShaderSurface, PopupList, PopupListPose, PopupMorph, liquid_glass_shader},
};
use plico_renderer::{
    PaintContext, Scene, ShaderEffectId, ShaderEffectSource, corner_shape::corner_shape,
    style::CornerRadii,
};

use crate::{BoxStyle, NodeId, PaintCx, Widget};

pub(super) const RADIUS: f32 = 24.;

mod morph;

enum Timeline {
    List(PopupList),
    Morph(PopupMorph),
}

pub(super) struct GlassPopup {
    pub(super) material: LiquidGlass,
    pub(super) rows: Option<NodeId>,
    timeline: Timeline,
    effects: [ShaderEffectId; 2],
    source: ShaderEffectSource,
}

impl GlassPopup {
    pub(super) fn new(
        material: LiquidGlass,
        centered: bool,
        now: Duration,
        open_at_rest: bool,
    ) -> Self {
        let timeline = match (centered, open_at_rest) {
            (true, true) => Timeline::Morph(PopupMorph::open_at_rest(now)),
            (true, false) => Timeline::Morph(PopupMorph::default()),
            (false, true) => Timeline::List(PopupList::open_at_rest(now)),
            (false, false) => Timeline::List(PopupList::default()),
        };
        let source = super::super::shader::validate(liquid_glass_shader().prefilter_backdrop(5.))
            .expect("the embedded glass shader must validate");
        Self {
            material,
            rows: None,
            timeline,
            effects: [ShaderEffectId::new(), ShaderEffectId::new()],
            source,
        }
    }

    pub(super) fn set_open(&mut self, now: Duration, open: bool) {
        match &mut self.timeline {
            Timeline::List(list) => {
                list.sample(now, open);
            }
            Timeline::Morph(morph) => {
                morph.sample(now, open);
            }
        }
    }

    pub(super) fn centered(&self) -> bool {
        matches!(self.timeline, Timeline::Morph(_))
    }

    pub(super) fn exit_duration(&self) -> Duration {
        if self.centered() {
            PopupMorph::EXIT_DURATION
        } else {
            PopupList::EXIT_DURATION
        }
    }

    pub(super) fn paint(
        &self,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
        anchor: Rect,
        geometry: super::GlassPaint,
    ) {
        let flipped = geometry.flipped;
        let open = geometry.open;
        let mut timeline = match self.timeline {
            Timeline::Morph(morph) => {
                self.paint_morph(cx, scene, anchor, geometry, morph);
                return;
            }
            Timeline::List(list) => list,
        };
        if timeline.sample(cx.now(), open) {
            cx.repaint_next_frame();
        }
        let [opening, tension, reveal] = timeline.frame();
        let trigger = rect_words(anchor);
        let panel = rect_words(cx.rect());
        let radius = RADIUS
            .min(cx.size().height * 0.5)
            .min(cx.size().width * 0.5);
        let shadow = ((opening - 0.93) / 0.07).clamp(0., 1.);
        if shadow > 0. {
            let fade = |mut value: plico::BoxShadow| {
                value.opacity *= shadow;
                value
            };
            let elevation = Elevation::LIQUID_POPUP;
            cx.paint_box(
                scene,
                &BoxStyle {
                    radius,
                    corner_smoothing: 0.,
                    elevation: Some(Elevation {
                        ambient: elevation.ambient.map(fade),
                        contact: elevation.contact.map(fade),
                    }),
                    ..BoxStyle::default()
                },
            );
        }
        let mut faces = self
            .material
            .popup_shader_surfaces(cx.theme(), [trigger[3] * 0.5 - trigger[1] * 0.5, radius]);
        let pose = PopupListPose::new(trigger, panel, flipped, radius, opening, tension);
        faces[1].values[0] = pose.radius;
        faces[1].values[14] = opening;
        if opening > 0. && opening < 1. {
            for (index, (bounds, face)) in [trigger, pose.panel].into_iter().zip(faces).enumerate()
            {
                self.paint_face(cx, scene, index, bounds, face, Some(pose.halves[index]));
            }
        } else if opening == 1. {
            let [_, face] = faces;
            self.paint_face(cx, scene, 1, panel, face, None);
        }

        if opening == 1. {
            cx.paint_children(scene);
        } else if reveal > 0. {
            self.paint_rows(cx, scene, reveal, radius);
        }
    }

    fn paint_rows(&self, cx: &mut PaintCx<'_>, scene: &mut Scene, reveal: f32, radius: f32) {
        let Some(list) = self.rows else {
            return;
        };
        // Compose declaration scopes and scroll placement without repainting the list container.
        let mut current = list;
        let mut parent = Affine::IDENTITY;
        while current != cx.node_id {
            let Some(pod) = cx.tree.get_pod(current) else {
                return;
            };
            parent = pod.placement() * parent;
            let Some(next) = pod.parent else {
                return;
            };
            current = next;
        }
        let count = cx.tree.pod(list).children.len();
        let clip = corner_shape(cx.rect(), CornerRadii::uniform(radius), 0.);
        scene.push_clip_layer(Affine::IDENTITY, &clip);
        for index in 0..count {
            let row = cx.tree.pod(list).children[index].1;
            let opacity = PopupList::row_opacity(reveal, index, count);
            let pod = cx.tree.pod(row);
            if opacity == 0.
                || pod.layout_hidden
                || pod.widget.as_deref().is_some_and(Widget::is_overlay)
            {
                continue;
            }
            let transform = Affine::translate((0., f64::from(6. * (1. - opacity)))) * parent;
            if opacity < 1. {
                let (_, size) = pod.displayed_box();
                let size = (f64::from(size.width), f64::from(size.height));
                let rect = (transform * pod.placement())
                    .transform_rect_bbox(Rect::from_origin_size((0., 0.), size));
                if rect.intersect(cx.rect()).is_zero_area() {
                    continue;
                }
                scene.push_layer(BlendMode::default(), opacity, Affine::IDENTITY, &rect, None);
            }
            cx.tree
                .paint_node_direct(row, transform, scene, cx.text, cx.theme);
            if opacity < 1. {
                scene.pop_layer();
            }
        }
        scene.pop_layer();
    }

    fn paint_face(
        &self,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
        index: usize,
        bounds: [f32; 4],
        surface: GlassShaderSurface,
        half: Option<[f32; 12]>,
    ) {
        let [left, top, right, bottom] = bounds;
        let outset = surface.outset;
        let mut paint = PaintContext::new(
            right - left + 2. * outset,
            bottom - top + 2. * outset,
            cx.device_scale(),
            cx.text(),
        );
        let values = match half {
            Some(geometry) => {
                let mut uniforms = [0.; 40];
                uniforms[..28].copy_from_slice(&surface.values);
                uniforms[28..].copy_from_slice(&geometry);
                uniforms.as_slice().into()
            }
            None => surface.values.as_slice().into(),
        };
        paint.draw_shader_effect(self.effects[index], self.source.clone(), 0., values);
        scene.append_scene(
            paint.finish(),
            Affine::translate((f64::from(left - outset), f64::from(top - outset))),
        );
    }
}

fn rect_words(rect: Rect) -> [f32; 4] {
    [
        rect.x0 as f32,
        rect.y0 as f32,
        rect.x1 as f32,
        rect.y1 as f32,
    ]
}
