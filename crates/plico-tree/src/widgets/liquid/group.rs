//! A group paints one glass face around its actions, including press feedback.

use plico::materials::GlassFace;
use std::cell::RefCell;

use crate::widget::prelude::*;

use plico::{Animation, Easing, LiquidGlass, ValueChannel};
use plico_renderer::ShaderEffectId;

use crate::{FlexDirection, widgets::panel_glass::GlassProgram};

/// One glass body for a row or column of actions.
#[must_use = "call .show(ui, ...) to declare the actions"]
pub struct ButtonGroup {
    direction: FlexDirection,
    style: BoxStyle,
}

impl ButtonGroup {
    impl_box_style_methods!(style);

    child_component!(container);
}

pub fn button_group(vertical: bool) -> ButtonGroup {
    ButtonGroup {
        direction: if vertical {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        },
        style: BoxStyle::default(),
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
    effect: ShaderEffectId,
    program: GlassProgram,
    motion: RefCell<[ValueChannel; 2]>,
}

impl Widget for GroupWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(self.direction)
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
}

impl GroupWidget {
    fn paint_glass(&self, cx: &mut PaintCx<'_>, scene: &mut Scene, glass: LiquidGlass) {
        let source = self.program.prefiltered(0.);
        let within =
            |node: Option<_>| node.is_some_and(|node| cx.tree.contains_node(cx.node_id, node));
        let targets = [within(cx.tree.hovered), within(cx.tree.pressed)];
        let mut samplers = self.motion.borrow_mut();
        let values = std::array::from_fn(|index| {
            let duration = Duration::from_millis([120, 150][index]);
            cx.sample_animation(
                &mut samplers[index],
                f32::from(targets[index]),
                Animation::tween(duration, Easing::EaseOut),
            )
            .0
        });
        let face = GlassFace::Group {
            vertical: self.direction == FlexDirection::Column,
            feedback: values,
        };
        let surface = glass.resolve_face(cx.theme(), self.style.radius, face);
        let margin = f64::from(surface.outset);
        let bounds = cx.rect().inflate(margin, margin);
        cx.paint_shader(
            scene,
            bounds,
            self.effect,
            source,
            0.,
            surface.values.as_slice().into(),
        );
    }
}

impl WidgetSpec for ButtonGroup {
    type Widget = GroupWidget;
    type Response = Response;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            GroupWidget {
                direction: self.direction,
                style: self.style,
                effect: ShaderEffectId::new(),
                program: GlassProgram::bind(),
                motion: RefCell::new([ValueChannel::new(0.); 2]),
            },
            Response::idle(!self.style.disabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let dirty = update_fields!(widget, self, LAYOUT_PAINT => style, direction);
        (dirty, Response::idle(!self.style.disabled))
    }
}
