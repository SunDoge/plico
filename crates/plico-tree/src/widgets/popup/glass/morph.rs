use kurbo::{Affine, Rect};
use peniko::BlendMode;
use plico::materials::{PopupMorph, PopupMorphPose};
use plico_renderer::{
    Scene,
    corner_shape::corner_shape,
    filter::{BlurEdge, GaussianBlur},
    style::CornerRadii,
};

use crate::{NodeId, PaintCx, widgets::ButtonWidget};

use super::{GlassPopup, RADIUS, rect_words};

impl GlassPopup {
    pub(super) fn paint_morph(
        &self,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
        anchor: Rect,
        geometry: super::super::GlassPaint,
        mut motion: PopupMorph,
    ) {
        if motion.sample(cx.now(), geometry.open) {
            cx.repaint_next_frame();
        }
        let radius = if geometry.menu { RADIUS } else { 26. };
        let pose = motion.pose(
            rect_words(anchor),
            rect_words(cx.rect()),
            radius,
            geometry.menu,
        );
        let mut face = self.material.popup_morph_surface(cx.theme(), pose.radius);
        face.values[14] = pose.frost;
        face.values[23] = f32::from(pose.expanded_face);
        self.paint_face(cx, scene, 1, pose.bounds, face, None);
        if !pose.expanded_face {
            let [trigger, _] = self
                .material
                .popup_shader_surfaces(cx.theme(), [pose.radius, radius]);
            self.paint_face(cx, scene, 0, pose.bounds, trigger, None);
        }
        paint_trigger_label(cx, scene, geometry.anchor_id, anchor, &pose);
        paint_contents(cx, scene, &pose);
    }
}

fn paint_trigger_label(
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
    anchor_id: NodeId,
    anchor: Rect,
    pose: &PopupMorphPose,
) {
    let opacity = pose.trigger_label_opacity;
    if opacity == 0. {
        return;
    }
    let Some(widget) = cx.tree.pod_mut(anchor_id).widget.take() else {
        return;
    };
    if let Some(trigger) = widget.as_any().downcast_ref::<ButtonWidget>() {
        let panel = cx.rect;
        cx.rect = anchor + kurbo::Vec2::new(0., f64::from(pose.trigger_shift));
        if opacity < 1. {
            scene.push_layer(
                BlendMode::default(),
                opacity,
                Affine::IDENTITY,
                &cx.rect(),
                None,
            );
        }
        trigger.paint_label(cx, scene);
        if opacity < 1. {
            scene.pop_layer();
        }
        cx.rect = panel;
    }
    cx.tree.pod_mut(anchor_id).widget = Some(widget);
}

fn paint_contents(cx: &mut PaintCx<'_>, scene: &mut Scene, pose: &PopupMorphPose) {
    if pose.content_opacity == 0. {
        return;
    }
    let viewport = cx.rect();
    let [left, top, right, bottom] = pose.bounds.map(f64::from);
    let morph = Rect::new(left, top, right, bottom);
    let scale = f64::from(pose.content_scale);
    let transform = Affine::translate(morph.center().to_vec2())
        * Affine::scale(scale)
        * Affine::translate(-viewport.center().to_vec2());
    if transform == Affine::IDENTITY && pose.content_blur == 0. && pose.content_opacity == 1. {
        cx.paint_children(scene);
        return;
    }
    let clip = corner_shape(morph, CornerRadii::uniform(pose.radius), 1.);
    scene.push_clip_layer(Affine::IDENTITY, &clip);
    let blur = (pose.content_blur > 0.).then_some(GaussianBlur {
        sigma: pose.content_blur,
        edge: BlurEdge::Transparent,
    });
    scene.push_layer(
        BlendMode::default(),
        pose.content_opacity,
        Affine::IDENTITY,
        &morph,
        blur,
    );
    let mut content = Scene::new();
    cx.paint_children(&mut content);
    if scale == 1. {
        scene.append_scene(content, transform);
    } else {
        scene.append_scale_animation(content, transform, cx.device_scale());
    }
    scene.pop_layer();
    scene.pop_layer();
}
