use std::{cell::RefCell, marker::PhantomData, rc::Rc, time::Duration};

use plico::KeyEvent;
use plico_renderer::{KeyPhase, SemanticNode, SemanticRole, UiEvent};

use crate::{AccessCx, BoxStyle, DirtyFlags, EventCx, EventResult, Widget, WidgetSpec};

pub(super) trait CollectionNavigation: Default + 'static {
    fn key_down(&mut self, event: &KeyEvent, now: Duration) -> bool;
}

/// A focusable collection surface whose controller defines its navigation policy.
pub(super) struct CollectionSurface<C> {
    role: SemanticRole,
    label: String,
    style: BoxStyle,
    controller: PhantomData<C>,
}

impl<C> CollectionSurface<C> {
    pub(super) fn new(role: SemanticRole, label: String, style: BoxStyle) -> Self {
        Self {
            role,
            label,
            style,
            controller: PhantomData,
        }
    }
}

pub(super) struct CollectionWidget<C> {
    role: SemanticRole,
    label: String,
    style: BoxStyle,
    controller: Rc<RefCell<C>>,
}

impl<C: CollectionNavigation> WidgetSpec for CollectionSurface<C> {
    type Widget = CollectionWidget<C>;
    type Response = Rc<RefCell<C>>;

    fn mount(self) -> (Self::Widget, Self::Response) {
        let controller = Rc::new(RefCell::new(C::default()));
        (
            CollectionWidget {
                role: self.role,
                label: self.label,
                style: self.style,
                controller: Rc::clone(&controller),
            },
            controller,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = widget.style.update(self.style);
        if widget.role != self.role || widget.label != self.label {
            widget.role = self.role;
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, Rc::clone(&widget.controller))
    }
}

impl<C: CollectionNavigation> Widget for CollectionWidget<C> {
    crate::widget::impl_taffy_box_style!(Column, layout);
    crate::widget::impl_paint_children!(style);

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let UiEvent::Key(key) = event
            && key.phase == KeyPhase::Down
            && self.controller.borrow_mut().key_down(key, cx.now())
        {
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}
