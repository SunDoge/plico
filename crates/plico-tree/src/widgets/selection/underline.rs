use std::{cell::Cell, time::Duration};

use kurbo::{Affine, Rect};
use plico::Easing;
use plico_motion::Animated;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use crate::{Color, NodeId, PaintCx, style::resolve_color};

#[derive(Default)]
pub(in crate::widgets) struct Underline {
    target: Option<NodeId>,
    motion: Cell<Option<Motion>>,
}

#[derive(Clone, Copy)]
struct Motion {
    target: NodeId,
    edges: [Animated; 2],
}

impl Underline {
    pub(super) fn set_target(&mut self, target: Option<NodeId>) -> bool {
        if self.target == target {
            return false;
        }
        self.target = target;
        if target.is_none() {
            self.motion.set(None);
        }
        true
    }

    pub(in crate::widgets) fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let Some(target) = self.target else { return };
        let Some(tab) = cx.tree.get_pod(target).filter(|tab| !tab.layout_hidden) else {
            return;
        };
        let spacing = f64::from(cx.theme().metrics.spacing);
        let left = f64::from(tab.origin.x) + spacing * 1.5;
        let right = f64::from(tab.origin.x) + f64::from(tab.size.width) - spacing * 1.5;
        if left >= right {
            return;
        }
        let bottom = f64::from(tab.origin.y) + f64::from(tab.size.height);
        let now = cx.now();
        let reduced = cx.display_preferences().reduce_motion;
        let mut motion = self.motion.get().unwrap_or_else(|| Motion {
            target,
            edges: [Animated::new(left), Animated::new(right)],
        });
        let duration = Duration::from_millis(u64::from(cx.theme().metrics.interaction_ms));
        for (edge, value) in motion.edges.iter_mut().zip([left, right]) {
            edge.set_reduced(reduced);
            if target != motion.target {
                edge.retarget(now, value, duration, Easing::EaseOut);
            } else if value != edge.target() {
                // A geometry change with the same selection is a layout update.
                edge.snap(value);
            }
        }
        motion.target = target;
        self.motion.set(Some(motion));
        if motion.edges.iter().any(|edge| edge.active(now)) {
            cx.repaint_next_frame();
        }

        let [left, right] = motion.edges.map(|edge| edge.value(now));
        let height = spacing * 0.5;
        let line = Rect::new(left, bottom - height, right, bottom);
        scene.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            resolve_color(cx.theme(), Color::Accent),
            None,
            &corner_shape(line, CornerRadii::uniform((height * 0.5) as f32), 0.),
        );
    }
}
