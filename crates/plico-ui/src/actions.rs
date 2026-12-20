use plico::{DropFormat, NativeDrop};
use plico_tree::{prelude::*, widgets::Button};

/// Circular contextual help. The accessible name describes the help topic.
pub fn help_button(label: &str) -> Button<'_> {
    button("?")
        .aria_label(label)
        .tooltip(label)
        .size(24., 24.)
        .padding(1.)
        .radius(12.)
        .corner_smoothing(0.)
        .font_size(14.)
        .weight(600)
}

/// A click requests a chooser from the host. No file is opened or decoded
/// during declaration. The caller owns validation and the selected image.
pub struct ImageWellResponse {
    pub choose: bool,
    pub dropped: Vec<NativeDrop>,
}

#[must_use]
pub struct ImageWell<'a> {
    label: &'a str,
    side: f32,
    disabled: bool,
}

pub fn image_well(label: &str) -> ImageWell<'_> {
    ImageWell {
        label,
        side: 80.,
        disabled: false,
    }
}

impl ImageWell<'_> {
    pub fn side(mut self, side: f32) -> Self {
        if side.is_finite() {
            self.side = side.max(24.);
        }
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> ImageWellResponse {
        let radius = f32::from(ui.theme().metrics.panel_radius());
        native_drop_target(&[DropFormat::Png, DropFormat::UriList], &[])
            .size(self.side, self.side)
            .disabled(self.disabled)
            .show(ui, |ui, drop| {
                let over = drop.over.is_some() && !self.disabled;
                let response = button_base(self.label)
                    .size_full()
                    .center()
                    .clip(true)
                    .disabled(self.disabled)
                    .radius(radius)
                    .border(
                        if over { 2. } else { 1. },
                        if over { Color::Accent } else { Color::Border },
                    )
                    .background(if over {
                        Color::Selection
                    } else {
                        Color::Control
                    })
                    .hover_background(Color::ControlHover)
                    .pressed_background(Color::ControlPressed)
                    .show_children(ui, content);
                ImageWellResponse {
                    choose: response.clicked(),
                    dropped: drop.dropped,
                }
            })
    }
}

/// A titled group with one accessible name, suitable for settings and inspectors.
pub fn group_box(legend: &str) -> GroupBox<'_> {
    GroupBox(legend)
}

#[must_use]
pub struct GroupBox<'a>(&'a str);
impl GroupBox<'_> {
    pub fn show<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        column()
            .width_full()
            .gap(6.)
            .group(self.0)
            .show(ui, |ui| {
                crate::TextRole::Label
                    .text(self.0)
                    .semantic_hidden()
                    .show(ui);
                crate::settings_group().show(ui, body).inner
            })
            .inner
    }
}
