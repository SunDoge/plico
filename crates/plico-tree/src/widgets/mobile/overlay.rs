use kurbo::{Affine, Rect};
use peniko::Fill;
use plico::Color;
use plico_renderer::{KeyPhase, PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Point, Scene,
    Size, Widget, WidgetSpec, style::resolve_color,
};

pub(super) trait PanelOrigin: Copy + 'static {
    fn origin(self, panel: &dyn Widget, viewport: Size, size: Size) -> Point;
}

pub(super) struct ModalOverlay<P> {
    viewport: Size,
    scrim_alpha: f32,
    no_dismiss: bool,
    placement: P,
}

impl<P> ModalOverlay<P> {
    pub(super) fn new(
        [width, height]: [f32; 2],
        scrim_alpha: f32,
        no_dismiss: bool,
        placement: P,
    ) -> Self {
        Self {
            viewport: Size::new(width, height),
            scrim_alpha,
            no_dismiss,
            placement,
        }
    }
}

pub(super) struct ModalOverlayWidget<P> {
    spec: ModalOverlay<P>,
    dismissed: bool,
}

impl<P: PanelOrigin> WidgetSpec for ModalOverlay<P> {
    type Widget = ModalOverlayWidget<P>;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ModalOverlayWidget {
                spec: self,
                dismissed: false,
            },
            false,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let spec = &mut widget.spec;
        let mut dirty = DirtyFlags::empty();
        if (spec.viewport.width - self.viewport.width).abs() > 0.5
            || (spec.viewport.height - self.viewport.height).abs() > 0.5
        {
            spec.viewport = self.viewport;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if (spec.scrim_alpha - self.scrim_alpha).abs() > 1e-3 {
            spec.scrim_alpha = self.scrim_alpha;
            dirty |= DirtyFlags::PAINT;
        }
        spec.no_dismiss = self.no_dismiss;
        (dirty, std::mem::take(&mut widget.dismissed))
    }
}

impl<P: PanelOrigin> Widget for ModalOverlayWidget<P> {
    fn is_overlay(&self) -> bool {
        true
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn wants_window_keys(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, _constraints: BoxConstraints) -> Size {
        let viewport = self.spec.viewport;
        let constraints = BoxConstraints::loose(viewport);
        for child in cx.children() {
            let size = cx.layout_child(child, constraints);
            let origin = cx
                .tree
                .pod(child)
                .widget
                .as_deref()
                .map_or(Point::ZERO, |panel| {
                    self.spec.placement.origin(panel, viewport, size)
                });
            cx.tree.set_child_origin(child, origin);
        }
        viewport
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let viewport = self.spec.viewport;
        let scrim = resolve_color(cx.theme(), Color::Literal(0x000000))
            .multiply_alpha(self.spec.scrim_alpha);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            scrim,
            None,
            &Rect::new(
                0.,
                0.,
                f64::from(viewport.width),
                f64::from(viewport.height),
            ),
        );
        cx.paint_children(scene);
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let dismiss = match event {
            UiEvent::Pointer(ev) => {
                ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary)
            }
            UiEvent::Key(ev) => ev.phase == KeyPhase::Down && ev.key == "Escape",
            _ => false,
        };
        if !dismiss {
            return EventResult::IGNORED;
        }
        if self.spec.no_dismiss {
            EventResult::HANDLED
        } else {
            self.dismissed = true;
            EventResult::REBUILD
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
    }

    crate::impl_widget_any!();
}
