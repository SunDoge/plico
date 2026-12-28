use kurbo::{Affine, Rect};
use plico::materials::GlassFace;
use plico::materials::{PopupMorph, PopupMorphPose};
use plico_renderer::{Scene, corner_shape::corner_shape, filter::GaussianBlur, style::CornerRadii};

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
        let morph = GlassFace::MorphPanel {
            frost: pose.frost,
            expanded: pose.expanded_face,
        };
        let face = self.material.resolve_face(cx.theme(), pose.radius, morph);
        self.paint_face(cx, scene, 1, pose.bounds, face, None);
        if !pose.expanded_face {
            let trigger = self
                .material
                .resolve_face(cx.theme(), pose.radius, GlassFace::Trigger);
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
    let Some(widget) = cx.tree.pod_mut(anchor_id).take_widget() else {
        return;
    };
    if let Some(trigger) = widget.as_any().downcast_ref::<ButtonWidget>() {
        let panel = cx.rect;
        cx.rect = anchor + kurbo::Vec2::new(0., f64::from(pose.trigger_shift));
        scene.fade(opacity, Some(cx.rect()), |scene| {
            trigger.paint_label(cx, scene);
        });
        cx.rect = panel;
    }
    cx.tree.pod_mut(anchor_id).restore_widget(widget);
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
    scene.push_clip(&clip);
    let blur = (pose.content_blur > 0.).then_some(GaussianBlur::new(pose.content_blur));
    scene.push_clipped_layer(
        plico_renderer::Layer::new(pose.content_opacity).blur(blur),
        &morph,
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
