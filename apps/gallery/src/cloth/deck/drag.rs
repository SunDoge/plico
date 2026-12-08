use plico_renderer::{PointerButton, PointerPhase, SemanticNode, SemanticRole, UiEvent};
use plico_tree::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size,
    Widget, WidgetSpec,
};

pub(super) struct DragRegion(Size);

impl DragRegion {
    pub(super) fn new(width: f32, height: f32) -> Self {
        Self(Size::new(width, height))
    }
}

pub(super) struct DragWidget {
    size: Size,
    pointer: Option<[f32; 2]>,
}

impl WidgetSpec for DragRegion {
    type Widget = DragWidget;
    type Response = Option<[f32; 2]>;

    fn mount(self) -> (DragWidget, Self::Response) {
        (
            DragWidget {
                size: self.0,
                pointer: None,
            },
            None,
        )
    }

    fn update(self, widget: &mut DragWidget) -> (DirtyFlags, Self::Response) {
        let dirty = if self.0 != widget.size {
            widget.size = self.0;
            DirtyFlags::LAYOUT
        } else {
            DirtyFlags::empty()
        };
        (dirty, widget.pointer)
    }
}

impl Widget for DragWidget {
    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(self.size)
    }

    fn paint(&self, _: &mut PaintCx<'_>, _: &mut Scene) {}

    fn interactive(&self) -> bool {
        true
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
        node.label = Some("Swipe or drag the photos".into());
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(event) = event else {
            return EventResult::IGNORED;
        };
        let rect = cx.rect();
        let position = [
            (event.position.x - rect.x0) as f32,
            (event.position.y - rect.y0) as f32,
        ];
        let pointer = match event.phase {
            PointerPhase::Down if event.button == Some(PointerButton::Primary) => Some(position),
            PointerPhase::Move if self.pointer.is_some() && event.buttons & 1 != 0 => {
                Some(position)
            }
            PointerPhase::Move | PointerPhase::Up | PointerPhase::Cancel
                if self.pointer.is_some() =>
            {
                None
            }
            _ => return EventResult::IGNORED,
        };
        if self.pointer == pointer {
            return EventResult::HANDLED;
        }
        self.pointer = pointer;
        EventResult::REBUILD
    }

    plico_tree::impl_widget_any!();
}
