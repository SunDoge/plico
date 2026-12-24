//! Window-relative modal geometry and compositing.

use kurbo::{Rect, Vec2};

use crate::{BoxConstraints, LayoutCx, PaintCx, Point, Scene, Size, style::Color};

use super::ModalWidget;

impl ModalWidget {
    pub(super) fn layout_surface(
        &mut self,
        cx: &mut LayoutCx<'_>,
        constraints: BoxConstraints,
    ) -> Size {
        // Modal occupies full window viewport so backdrop intercepts background clicks.
        let vw = constraints.max.width;
        let vh = constraints.max.height;
        let children = cx.children();
        let panel_w = if self.alert {
            let metrics = cx.theme().metrics;
            let room = (vw - f32::from(metrics.space(10))).max(0.);
            let actions = children.last().copied().map_or(0., |id| {
                cx.layout_child(
                    id,
                    BoxConstraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
                )
                .width
            });
            (actions + self.style.padding.left + self.style.padding.right)
                .clamp(f32::from(metrics.space(75)).min(room), room)
        } else {
            let room = (vw - 32.).max(0.);
            let max_panel_w = match self.style.max_width {
                crate::Length::Px(v) => v.min(room),
                _ => 420.0_f32.min(room),
            };
            match self.style.width {
                crate::Length::Px(v) => v.min(room),
                _ => max_panel_w,
            }
        };
        let inner_w = (panel_w - self.style.padding.left - self.style.padding.right).max(0.);
        let vertical_insets = self.style.padding.top + self.style.padding.bottom;
        let height_limit = match self.style.max_height {
            crate::Length::Px(height) => height.min(vh - 32.).max(0.),
            _ => (vh - 32.).max(0.),
        };
        let panel_h = if self.alert {
            let inner_limit = (height_limit - vertical_insets).max(0.);
            let [body, actions] = children.as_slice() else {
                return Size::new(vw, vh);
            };
            let constrained = |max_height| BoxConstraints {
                min: Size::new(inner_w, 0.),
                max: Size::new(inner_w, max_height),
            };
            let action_height = cx.layout_child(*actions, constrained(inner_limit)).height;
            let body_limit = (inner_limit - action_height - self.style.gap).max(0.);
            let body_height = cx.layout_child(*body, constrained(body_limit)).height;
            (vertical_insets + body_height + self.style.gap + action_height).min(height_limit)
        } else {
            let [body] = children.as_slice() else {
                return Size::new(vw, vh);
            };
            let inner_limit = (height_limit - vertical_insets).max(0.);
            let body_height = cx
                .layout_child(
                    *body,
                    BoxConstraints {
                        min: Size::new(inner_w, 0.),
                        max: Size::new(inner_w, inner_limit),
                    },
                )
                .height;
            (vertical_insets + body_height).min(height_limit)
        };
        let px = ((vw - panel_w) * 0.5).max(0.);
        let py = ((vh - panel_h) * 0.5).max(0.);
        self.panel_rect = Rect::new(
            f64::from(px),
            f64::from(py),
            f64::from(px + panel_w),
            f64::from(py + panel_h),
        );

        let mut cy = py + self.style.padding.top;
        for (i, child) in children.iter().copied().enumerate() {
            if i > 0 {
                cy += self.style.gap;
            }
            let sz = cx.tree.pod(child).size;
            cx.place_child(child, Point::new(px + self.style.padding.left, cy));
            cy += sz.height;
        }
        Size::new(vw, vh)
    }

    pub(super) fn paint_surface(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let progress = self.presence.sample(cx, self.open);
        if progress <= 0. {
            return;
        }
        let alpha = self
            .backdrop_alpha
            .unwrap_or(if self.alert { 102 } else { 110 });
        let backdrop = peniko::Color::from_rgba8(0, 0, 0, alpha).multiply_alpha(progress);
        scene.fill_shape(backdrop, &cx.rect());

        let mut panel_style = self.style;
        panel_style.background.get_or_insert(Color::Panel);
        if !self.alert && panel_style.border_width == 0. {
            panel_style.border_width = 1.;
            panel_style.border_color = Some(Color::Border);
        }
        let previous = cx.rect;
        if progress < 1. {
            scene.push_opacity_layer(progress);
        }
        let scale = cx.theme().metrics.overlay_start_scale;
        let zoom = scale > 0. && scale < 1.;
        let offset = if zoom {
            Vec2::ZERO
        } else {
            Vec2::new(0., f64::from(8. * (1. - progress)))
        };
        super::super::overlay_presence::paint_transformed(
            cx,
            scene,
            progress,
            self.panel_rect.center(),
            Vec2::ZERO,
            |cx, scene| {
                cx.rect = self.panel_rect + offset;
                super::super::panel_glass::paint_panel(
                    self.glass.as_deref(),
                    panel_style,
                    cx,
                    scene,
                );
                // Child placement is relative to the overlay. Only its paint origin moves.
                cx.rect = previous + offset;
                cx.paint_children(scene);
                cx.rect = previous;
            },
        );
        if progress < 1. {
            scene.pop_layer();
        }
    }
}
