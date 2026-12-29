use crate::widget::prelude::*;
use plico_renderer::SemanticPopup;

use crate::widgets::{Button, ButtonWidget};

pub(super) enum SelectInput {
    Toggle,
    Commit,
    Move(Direction),
    Type(char, Duration),
    Close,
}

pub(super) enum Direction {
    Previous,
    Next,
    First,
    Last,
}

#[derive(plico::Defaults)]
#[required(button, open, value)]
pub(super) struct Trigger {
    button: ButtonWidget,
    open: bool,
    value: String,
    active: Option<NodeId>,
    search_editor: Option<NodeId>,
    pending: Option<SelectInput>,
}

impl Trigger {
    pub(super) fn active(&self) -> Option<NodeId> {
        self.active
    }

    pub(super) fn highlight(&mut self, active: Option<NodeId>, search_editor: Option<NodeId>) {
        self.active = active;
        self.search_editor = search_editor;
    }
}

impl Widget for Trigger {
    crate::widget::delegate_widget!(button: layout, paint, taffy_style, interactive, focusable, pointer_cursor, clips_children);

    fn focus_ring_outset(&self) -> f64 {
        self.button.focus_ring_outset()
    }

    fn activate(&mut self) -> EventResult {
        if !self.focusable() {
            return EventResult::IGNORED;
        }
        self.pending = Some(SelectInput::Toggle);
        EventResult::REBUILD
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        if !focused && self.open {
            self.pending = Some(SelectInput::Close);
        }
        DirtyFlags::PAINT
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if !self.focusable() {
            return EventResult::IGNORED;
        }
        let UiEvent::Key(key) = event else {
            return self.button.on_event(cx, event);
        };
        if !cx.focused() || key.phase != KeyPhase::Down {
            return EventResult::IGNORED;
        }
        let only_shift = key.modifiers.is_empty() || key.modifiers == Modifiers::SHIFT;
        if !only_shift {
            return EventResult::IGNORED;
        }
        let input = match key.key.as_str() {
            "ArrowUp" if key.modifiers.is_empty() => SelectInput::Move(Direction::Previous),
            "ArrowDown" if key.modifiers.is_empty() => SelectInput::Move(Direction::Next),
            "Home" if self.open && key.modifiers.is_empty() => SelectInput::Move(Direction::First),
            "End" if self.open && key.modifiers.is_empty() => SelectInput::Move(Direction::Last),
            " " | "Space" | "Enter" if key.modifiers.is_empty() && !key.repeat => {
                SelectInput::Commit
            }
            _ => match key.character() {
                Some(ch) if ch != ' ' => SelectInput::Type(ch, cx.now()),
                _ => return EventResult::IGNORED,
            },
        };
        self.pending = Some(input);
        EventResult::REBUILD.consuming_key_text()
    }

    fn accessibility_focus_proxy(&self) -> Option<NodeId> {
        self.search_editor
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.button.accessibility(cx, node);
        node.role = SemanticRole::ComboBox;
        node.value = Some(self.value.clone());
        node.states.expanded = Some(self.open);
        node.states.popup = Some(SemanticPopup::ListBox);
        node.active_descendant = self.active.filter(|_| self.open).map(NodeId::raw);
    }
}

pub(super) struct TriggerSpec<'a> {
    pub(super) button: Button<'a>,
    pub(super) open: bool,
    pub(super) value: &'a str,
}

impl WidgetSpec for TriggerSpec<'_> {
    type Widget = Trigger;
    type Response = Option<SelectInput>;

    fn mount(self) -> (Trigger, Self::Response) {
        let (button, _) = self.button.mount();
        (
            Trigger::with_defaults(button, self.open, self.value.into()),
            None,
        )
    }

    fn update(self, widget: &mut Trigger) -> (DirtyFlags, Self::Response) {
        let (mut dirty, response): (_, Response) = self.button.update(&mut widget.button);
        if self.open != widget.open || self.value != widget.value {
            widget.open = self.open;
            self.value.clone_into(&mut widget.value);
            dirty |= DirtyFlags::ACCESS;
        }
        let input = widget
            .pending
            .take()
            .or_else(|| response.clicked().then_some(SelectInput::Toggle));
        (dirty, input)
    }
}
