//! Branch disclosure for trees, sidebar sections and collection-backed outlines.
use std::{cell::RefCell, rc::Rc};

use crate::widget::prelude::*;
use plico::{Direction, icons};

use super::{BoundIcon, data_table::CollectionController};
use crate::style::FlexDirection;

/// Bind the arrow when a caller supplies an expansion state. The current
/// direction and state are still sampled when the row is declared.
pub(super) struct Branch<'a> {
    pub open: &'a mut bool,
    arrow: fn(bool, Direction) -> BoundIcon,
}

impl<'a> Branch<'a> {
    #[inline]
    pub fn new(open: &'a mut bool) -> Self {
        Self { open, arrow }
    }

    pub fn icon(&self, direction: Direction) -> BoundIcon {
        (self.arrow)(*self.open, direction)
    }
}

pub(super) fn arrow(open: bool, direction: Direction) -> BoundIcon {
    BoundIcon::new(if open {
        &icons::CHEVRON_DOWN
    } else if direction.is_rtl() {
        &icons::CHEVRON_LEFT
    } else {
        &icons::CHEVRON_RIGHT
    })
}

pub(super) enum Target {
    TreeRow,
    Collection {
        controller: Rc<RefCell<CollectionController>>,
        index: usize,
    },
}

pub(super) struct Disclosure {
    pub label: &'static str,
    pub owner: NodeId,
    pub size: f32,
    pub target: Target,
}

#[derive(plico::Defaults)]
#[required(spec)]
pub(super) struct DisclosureWidget {
    spec: Disclosure,
    pressed: bool,
    toggled: bool,
}

impl Widget for DisclosureWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle::default()
            .square(self.spec.size)
            .center()
            .shrink(0.)
            .to_taffy_flex(FlexDirection::Row)
    }

    crate::widget::capabilities!(interactive = true);

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Pointer(pointer) = event else {
            return EventResult::IGNORED;
        };
        let plain_tree = matches!(self.spec.target, Target::TreeRow);
        match pointer.phase {
            PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                self.pressed = true;
                cx.focus_node(self.spec.owner);
                EventResult::HANDLED.with_rebuild(plain_tree)
            }
            PointerPhase::Up if self.pressed && pointer.button == Some(PointerButton::Primary) => {
                self.pressed = false;
                if plain_tree {
                    cx.focus_node(self.spec.owner);
                }
                if !cx.rect().contains((pointer.position.x, pointer.position.y)) {
                    return EventResult::HANDLED;
                }
                match &self.spec.target {
                    Target::TreeRow => {
                        self.toggled = true;
                        EventResult::HANDLED.with_rebuild(true)
                    }
                    Target::Collection { controller, index } => {
                        controller.borrow_mut().toggle_disclosure(*index);
                        EventResult::REBUILD
                    }
                }
            }
            PointerPhase::Cancel => {
                self.pressed = false;
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Button;
        node.label = Some(self.spec.label.into());
    }
}

impl WidgetSpec for Disclosure {
    type Widget = DisclosureWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (DisclosureWidget::with_defaults(self), false)
    }

    fn update(mut self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty |= DirtyFlags::ACCESS.only_if(widget.spec.label != self.label);
        if (widget.spec.size - self.size).abs() > f32::EPSILON {
            dirty |= DirtyFlags::LAYOUT;
        } else {
            self.size = widget.spec.size;
        }
        widget.spec = self;
        (dirty, std::mem::take(&mut widget.toggled))
    }
}
