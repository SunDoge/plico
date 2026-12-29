use std::{cell::RefCell, marker::PhantomData, rc::Rc};

use crate::widget::prelude::*;
use plico::KeyEvent;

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
        dirty |= update_fields!(widget, self, ACCESS => role, label);
        (dirty, Rc::clone(&widget.controller))
    }
}

impl<C: CollectionNavigation> Widget for CollectionWidget<C> {
    crate::widget::impl_taffy_box_style!(Column, paint);

    crate::widget::capabilities!(focusable = true, interactive = true);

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
        node.set_role_and_label(self.role, &self.label);
    }
}
