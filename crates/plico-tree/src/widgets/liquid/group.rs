//! A group paints one glass face around its actions, including press feedback.

use std::{cell::RefCell, sync::OnceLock, time::Duration};

use kurbo::Affine;
use plico::{Animation, Easing, LiquidGlass, ValueChannel, materials::liquid_glass_shader};
use plico_renderer::{
    PaintContext, Scene, SemanticNode, SemanticRole, ShaderEffectId, ShaderEffectSource,
};

use crate::{
    AccessCx, Align, BoxConstraints, BoxStyle, Color, DirtyFlags, FlexDirection, InnerResponse,
    LayoutCx, PaintCx, Size, Ui, Widget, WidgetSpec,
    widgets::{flex::TaffyLayout, shader::validate},
};

/// One glass body for a row or column of actions.
#[must_use = "call .show(ui, ...) to declare the actions"]
pub struct ButtonGroup {
    direction: FlexDirection,
    style: BoxStyle,
    now: Duration,
}

impl ButtonGroup {
    crate::impl_box_style_methods!(style);

    pub fn show<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.now = ui.now();
        let (_, response, inner) = ui.container(self, children);
        InnerResponse { inner, response }
    }
}

pub fn button_group(vertical: bool) -> ButtonGroup {
    ButtonGroup {
        direction: if vertical {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        },
        style: BoxStyle::default(),
        now: Duration::ZERO,
    }
    .radius(20.)
    .corner_smoothing(0.)
    .padding(4.)
    .gap(0.)
    .align(Align::Center)
    .material(LiquidGlass {
        tint: Color::Literal(0xffffff),
        tint_opacity: 1.,
        ..LiquidGlass::clear()
    })
}

pub struct GroupWidget {
    direction: FlexDirection,
    style: BoxStyle,
    layout: TaffyLayout,
    effect: ShaderEffectId,
    motion: RefCell<[ValueChannel; 2]>,
}

impl Widget for GroupWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(self.direction)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.layout.run(self.taffy_style(), cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if let Some(glass) = self
            .style
            .material
            .map(|glass| glass.follow_preferences(cx.display_preferences()))
            && glass.enabled
        {
            self.paint_glass(cx, scene, glass);
        } else {
            cx.paint_box(scene, &self.style);
        }
        cx.paint_box_children(scene, &self.style);
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
    }

    crate::impl_widget_any!();
}

impl GroupWidget {
    fn paint_glass(&self, cx: &mut PaintCx<'_>, scene: &mut Scene, glass: LiquidGlass) {
        static SHADER: OnceLock<ShaderEffectSource> = OnceLock::new();
        let source = SHADER.get_or_init(|| {
            validate(liquid_glass_shader().prefilter_backdrop(0.))
                .expect("the embedded button group shader must validate")
        });
        let within =
            |node: Option<_>| node.is_some_and(|node| cx.tree.contains_node(cx.node_id, node));
        let targets = [within(cx.tree.hovered), within(cx.tree.pressed)];
        let mut samplers = self.motion.borrow_mut();
        let mut moving = false;
        let values = std::array::from_fn(|index| {
            let duration = Duration::from_millis([120, 150][index]);
            let (value, pending) = samplers[index].sample(
                cx.now(),
                f32::from(targets[index]),
                Animation::tween(duration, Easing::EaseOut),
                cx.display_preferences().reduce_motion,
            );
            moving |= pending;
            value
        });
        if moving {
            cx.repaint_next_frame();
        }
        let surface = glass.button_group_shader_surface(
            cx.theme(),
            self.style.radius,
            self.direction == FlexDirection::Column,
            values,
        );
        let outset = surface.outset;
        let size = cx.size();
        let mut paint = PaintContext::new(
            size.width + 2. * outset,
            size.height + 2. * outset,
            cx.device_scale(),
            cx.text(),
        );
        paint.draw_shader_effect(
            self.effect,
            source.clone(),
            0.,
            surface.values.as_slice().into(),
        );
        let inset = -f64::from(outset);
        scene.append_scene(paint.finish(), Affine::translate((inset, inset)));
    }
}

impl WidgetSpec for ButtonGroup {
    type Widget = GroupWidget;
    type Response = crate::Response;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            GroupWidget {
                direction: self.direction,
                style: self.style,
                layout: TaffyLayout::default(),
                effect: ShaderEffectId::new(),
                motion: RefCell::new([ValueChannel::new(0., self.now); 2]),
            },
            crate::Response {
                enabled: !self.style.disabled,
                ..Default::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let dirty = if widget.style != self.style || widget.direction != self.direction {
            widget.style = self.style;
            widget.direction = self.direction;
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        (
            dirty,
            crate::Response {
                enabled: !self.style.disabled,
                ..Default::default()
            },
        )
    }
}
