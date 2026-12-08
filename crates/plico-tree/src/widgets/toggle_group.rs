//! Joined controls with roving focus, following MyGO ui/toggle.go at e577a4d7.
use plico::Direction;

use super::{FlexWidget, row};
use crate::{BoxStyle, Color, NodeId, Ui};

pub(crate) struct GroupFocus {
    pub(crate) direction: Direction,
    pub(crate) last_focus: Option<NodeId>,
    pub(super) equal: bool,
    pub(crate) disabled: bool,
}

impl GroupFocus {
    pub(super) fn new(equal: bool, style: BoxStyle) -> Self {
        Self {
            direction: style.direction,
            equal,
            disabled: style.disabled,
            last_focus: None,
        }
    }

    pub(super) fn configure(&mut self, equal: bool, style: BoxStyle) {
        self.direction = style.direction;
        self.equal = equal;
        self.disabled = style.disabled;
    }
}

pub(super) fn parent_group<'a>(ui: &'a Ui<'_>) -> Option<&'a GroupFocus> {
    ui.tree
        .pod(ui.parent)
        .widget
        .as_deref()?
        .as_any()
        .downcast_ref::<FlexWidget>()?
        .toggle_group
        .as_deref()
}

/// Theme track for independent toggle buttons and actions, with one Tab stop.
#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct ToggleGroup {
    label: String,
    width: Option<crate::Length>,
    equal: bool,
    disabled: bool,
}

pub fn toggle_group(label: impl Into<String>) -> ToggleGroup {
    ToggleGroup {
        label: label.into(),
        width: None,
        equal: false,
        disabled: false,
    }
}

impl ToggleGroup {
    pub fn width(mut self, width: impl Into<crate::Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Share the track width equally between direct button children.
    pub fn fill_equally(mut self) -> Self {
        self.equal = true;
        self
    }

    pub fn show<R>(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let metrics = ui.theme().metrics;
        let inset = f32::from(metrics.spacing) * 0.5;
        let direction = ui.env::<Direction>().copied().unwrap_or_default();
        let mut track = row()
            .group(self.label)
            .direction(direction)
            .with_toggle_group(self.equal)
            .align(crate::Align::Stretch)
            .shrink(0.)
            .disabled(self.disabled)
            .padding(inset)
            .gap(inset)
            .radius(f32::from(metrics.radius))
            .background(Color::Surface)
            .border(1., Color::Border);
        if let Some(width) = self.width {
            track = track.width(width);
        } else if self.equal {
            track = track.width_full();
        }
        track.show(ui, children).inner
    }
}
