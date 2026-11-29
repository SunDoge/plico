//! Toggle buttons and their track follow MyGO ui/toggle.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{ButtonBase, Key, Layout, WidgetRole, prelude::*, ui::ButtonContext};

/// A persistent pressed button. Each button owns an independent boolean.
pub fn toggle_button<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
    on: &'t mut bool,
) -> ToggleButton<'u, 'e, 't> {
    let context = cx.button_context;
    let pressed = *on;
    let mut toggle = toggle_base(cx, label, on);
    toggle.button = toggle.button.toggle_appearance(context, pressed);
    toggle.text = label;
    toggle
}

/// Unstyled persistent button for custom content and appearance.
pub fn toggle_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
    on: &'t mut bool,
) -> ToggleButton<'u, 'e, 't> {
    ToggleButton {
        button: button_base(cx, label)
            .semantic_role(WidgetRole::ToggleButton)
            .checked(*on)
            .align(Align::Center)
            .justify(Justify::Center)
            .shrink(0.),
        on,
        text: "",
    }
}

#[must_use = "call response, changed or children to declare the toggle"]
pub struct ToggleButton<'u, 'e, 't> {
    button: ButtonBase<'u, 'e, 't>,
    on: &'t mut bool,
    text: &'t str,
}

impl ImplicitKey for ToggleButton<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.button.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.button = self.button.set_key(key);
        self
    }
}

impl ToggleButton<'_, '_, '_> {
    pub fn label(mut self, label: &str) -> Self {
        self.button = self.button.accessible_label(label);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    pub fn changed(self) -> bool {
        self.response().changed()
    }

    pub fn response(self) -> ToggleButtonResponse {
        let label = self.text;
        self.children(|cx| {
            if !label.is_empty() {
                text(cx, label)
                    .min_width(0.)
                    .ellipsis(true)
                    .semantic_hidden();
            }
        })
    }

    pub fn children(self, build: impl FnOnce(&mut UiContext<'_>)) -> ToggleButtonResponse {
        let response = self.button.children(build).response;
        let changed = response.clicked();
        if changed {
            *self.on = !*self.on;
        }
        ToggleButtonResponse {
            changed,
            pressed: *self.on,
        }
    }
}

impl<F> std::ops::Add<F> for ToggleButton<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>),
{
    type Output = ToggleButtonResponse;

    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToggleButtonResponse {
    changed: bool,
    pressed: bool,
}

impl ToggleButtonResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }

    /// The controlled value after applying this frame's activation.
    pub const fn pressed(self) -> bool {
        self.pressed
    }
}

pub(super) fn segment_track<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    let metrics = cx.theme().metrics;
    let inset = f32::from(metrics.spacing) * 0.5;
    row(cx)
        .align(Align::Stretch)
        .shrink(0.)
        .padding(inset)
        .gap(inset)
        .radius(f32::from(metrics.radius))
        .background(Color::Control)
        .border(1., Color::Border)
}

/// A shared track for independent toggles and momentary buttons.
pub fn toggle_group<'u, 'e>(cx: &'u mut UiContext<'e>, label: &str) -> ToggleGroup<'u, 'e> {
    ToggleGroup {
        layout: segment_track(cx)
            .semantic_role(WidgetRole::Group)
            .semantic_label(label)
            .focus_group(FocusAxis::BothRoving),
        equal: false,
    }
}

#[must_use = "call children to declare the toggle group"]
pub struct ToggleGroup<'u, 'e> {
    layout: Layout<'u, 'e>,
    equal: bool,
}

impl ImplicitKey for ToggleGroup<'_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl ToggleGroup<'_, '_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.layout = self.layout.disabled(disabled);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout = self.layout.width(width);
        self
    }

    /// Fill the available width and give each styled button an equal share.
    pub fn fill_equally(mut self) -> Self {
        self.layout = self.layout.width(percent(100.));
        self.equal = true;
        self
    }

    pub fn children<R>(self, build: impl FnOnce(&mut UiContext<'_>) -> R) -> R {
        self.layout
            .button_context(ButtonContext::Segment { equal: self.equal })
            .children(build)
            .inner
    }
}

impl<F, R> std::ops::Add<F> for ToggleGroup<'_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = R;

    fn add(self, build: F) -> R {
        self.children(build)
    }
}
