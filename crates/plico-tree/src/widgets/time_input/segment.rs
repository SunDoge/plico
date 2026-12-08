use plico_renderer::{KeyPhase, PointerPhase, PointerType, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size,
    Widget, WidgetSpec,
    widgets::{Button, ButtonWidget},
};

#[derive(Clone, Copy)]
pub(super) enum Action {
    Digit(u8),
    Move(isize),
    Step(i8),
    Value(u8),
}

pub(super) struct SegmentSpec<'a> {
    pub(super) visual: Button<'a>,
    pub(super) range: (u8, u8),
    pub(super) value: u8,
    pub(super) day_period: Option<&'a str>,
    pub(super) initials: Option<[char; 2]>,
}

pub(super) struct SegmentWidget {
    visual: ButtonWidget,
    model: Model,
    pending: Option<Action>,
}

#[derive(PartialEq, Eq)]
struct Model {
    range: (u8, u8),
    value: u8,
    day_period: Option<String>,
    initials: Option<[char; 2]>,
}

impl Model {
    fn key(&self, key: &str) -> Option<Action> {
        match key {
            "ArrowUp" => Some(Action::Step(1)),
            "ArrowDown" => Some(Action::Step(-1)),
            "ArrowLeft" => Some(Action::Move(-1)),
            "ArrowRight" => Some(Action::Move(1)),
            _ => self.character(key),
        }
    }

    fn character(&self, text: &str) -> Option<Action> {
        let mut chars = text.chars();
        let key = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        if let Some([am, pm]) = self.initials {
            let lower = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
            if lower(key, pm) || key.eq_ignore_ascii_case(&'p') {
                Some(Action::Value(1))
            } else if lower(key, am) || key.eq_ignore_ascii_case(&'a') {
                Some(Action::Value(0))
            } else {
                None
            }
        } else {
            key.to_digit(10).map(|digit| Action::Digit(digit as u8))
        }
    }
}

impl Widget for SegmentWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.visual.layout(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.visual.paint(cx, scene);
    }

    fn taffy_style(&self) -> taffy::Style {
        self.visual.taffy_style()
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let action = match event {
            UiEvent::Key(key)
                if cx.focused()
                    && key.phase == KeyPhase::Down
                    && (key.modifiers.is_empty() || key.modifiers == plico::Modifiers::SHIFT) =>
            {
                self.model.key(&key.key)
            }
            UiEvent::TextInput(text) if cx.focused() => self.model.character(text),
            UiEvent::Pointer(pointer) => {
                let response = self.visual.on_event(cx, event);
                if pointer.phase == PointerPhase::Up
                    && pointer.properties.pointer_type == PointerType::Touch
                    && self.model.initials.is_some()
                    && response.request_rebuild
                {
                    Some(Action::Step(1))
                } else {
                    return response;
                }
            }
            _ => None,
        };
        if action.is_some() {
            self.pending = action;
            EventResult {
                consume_key_text: true,
                ..EventResult::REBUILD
            }
        } else {
            EventResult::IGNORED
        }
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if !value.is_finite() {
            return EventResult::IGNORED;
        }
        let (min, max) = self.model.range;
        self.pending = Some(Action::Value(
            value.round().clamp(f64::from(min), f64::from(max)) as u8,
        ));
        EventResult::REBUILD
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        self.pending = Some(Action::Step(if increase { 1 } else { -1 }));
        EventResult::REBUILD
    }

    fn accessibility(&self, cx: &AccessCx<'_>, node: &mut SemanticNode) {
        self.visual.accessibility(cx, node);
        node.role = SemanticRole::SpinButton;
        node.min_numeric_value = Some(f64::from(self.model.range.0));
        node.max_numeric_value = Some(f64::from(self.model.range.1));
        node.numeric_value = Some(f64::from(self.model.value));
        node.numeric_value_step = Some(1.);
        node.value.clone_from(&self.model.day_period);
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for SegmentSpec<'_> {
    type Widget = SegmentWidget;
    type Response = Option<Action>;

    fn mount(self) -> (SegmentWidget, Self::Response) {
        (
            SegmentWidget {
                visual: self.visual.mount().0,
                model: Model {
                    range: self.range,
                    value: self.value,
                    day_period: self.day_period.map(str::to_owned),
                    initials: self.initials,
                },
                pending: None,
            },
            None,
        )
    }

    fn update(self, widget: &mut SegmentWidget) -> (DirtyFlags, Self::Response) {
        let (mut dirty, _) = self.visual.update(&mut widget.visual);
        if widget.model.range != self.range
            || widget.model.value != self.value
            || widget.model.day_period.as_deref() != self.day_period
            || widget.model.initials != self.initials
        {
            widget.model = Model {
                range: self.range,
                value: self.value,
                day_period: self.day_period.map(str::to_owned),
                initials: self.initials,
            };
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, widget.pending.take())
    }
}
