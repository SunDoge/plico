//! MyGO plugins/glass/glass.go (MIT). Retarget hover and press independently on the paint clock.

use std::{cell::Cell, time::Duration};

use plico::{Animated, Easing};

use crate::widgets::panel_glass::{GlassProgram, PanelGlass, paint_material};
use crate::{BoxStyle, LiquidGlass, PaintCx, Scene};

pub(super) struct GlassMotion {
    surface: PanelGlass,
    channels: Cell<[Animated; 2]>,
}

impl GlassMotion {
    pub(super) fn new(program: GlassProgram) -> Box<Self> {
        Box::new(Self {
            surface: PanelGlass::new(program),
            channels: Cell::new([Animated::new(0.); 2]),
        })
    }

    pub(super) fn paint(
        &self,
        glass: LiquidGlass,
        mut style: BoxStyle,
        cx: &mut PaintCx<'_>,
        scene: &mut Scene,
    ) {
        let mut glass = glass.follow_preferences(cx.display_preferences());
        glass.enabled &= !style.disabled;
        style.material = Some(glass);
        let feedback = if glass.enabled && glass.interactive {
            let mut channels = self.channels.get();
            let now = cx.now();
            let targets = [cx.hovered(), cx.pressed()];
            for ((channel, target), duration) in channels.iter_mut().zip(targets).zip([120, 150]) {
                channel.set_reduced(glass.reduce_motion);
                channel.retarget(
                    now,
                    f64::from(target),
                    Duration::from_millis(duration),
                    Easing::Linear,
                );
                if channel.active(now) {
                    cx.repaint_next_frame();
                }
            }
            self.channels.set(channels);
            Some(channels.map(|channel| channel.value(now) as f32))
        } else {
            self.channels.set([Animated::new(0.); 2]);
            None
        };
        paint_material(Some(&self.surface), style, feedback, cx, scene);
    }
}
