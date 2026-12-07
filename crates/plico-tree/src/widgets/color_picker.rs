//! Color controls following MyGO ui/colorpicker.go at e577a4d7 (MIT, third_party/mygo-LICENSE).

mod controls;
mod paint;

use std::{borrow::Cow, rc::Rc};

use plico::{
    AttachmentPoint, Direction, Localizer, Motion,
    color_edit::{Hsva, SWATCHES, hex_of, parse_hex},
};
use plico_renderer::{SemanticPopup, SemanticRole};

use super::{
    button_base, column, grid,
    popup::{Placement, Portal},
    row, text_input,
};
use crate::{Align, Color, Length, Ui, fr};

use controls::{Square, Swatch, channel_slider};
use paint::Channel;

#[must_use = "call .show(ui) to render"]
pub struct ColorPicker<'a> {
    color: &'a mut Color,
    focus: bool,
}

pub fn color_picker(color: &mut Color) -> ColorPicker<'_> {
    ColorPicker {
        color,
        focus: false,
    }
}

struct State {
    hsv: Hsva,
    last: u32,
    hex: String,
}

impl State {
    fn new(rgba: u32) -> Self {
        Self {
            hsv: Hsva::from_rgba(rgba),
            last: rgba,
            hex: hex_of(rgba),
        }
    }

    fn apply(&mut self, color: &mut Color) {
        let rgba = self.hsv.rgba();
        if rgba != self.last {
            let [r, g, b, a] = rgba.to_be_bytes();
            *color = Color::rgba(r, g, b, a);
            self.last = rgba;
        }
        self.hex = hex_of(rgba);
    }
}

impl ColorPicker<'_> {
    /// Returns whether the displayed color changed.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let rgba = ui.theme().resolve_rgba(*self.color);
        ui.local(
            || State::new(rgba),
            |state, ui| {
                if state.last != rgba {
                    *state = State::new(rgba);
                }
                self.declare(ui, state, rgba)
            },
        )
    }

    fn declare(self, ui: &mut Ui<'_>, state: &mut State, rgba: u32) -> bool {
        let before = state.hsv;
        let metrics = ui.theme().metrics;
        let space = f32::from(metrics.spacing);
        let inherited = ui.env::<Rc<dyn Localizer>>().cloned();
        let locale = inherited.as_deref().unwrap_or_else(|| plico::english());
        column()
            .width(metrics.space(60))
            .max_width(Length::Percent(100.))
            .gap(space * 2.5)
            .shrink(0.)
            .show(ui, |ui| {
                square(ui, locale, state, self.color, self.focus);
                let hue = locale.text("color-hue", "Hue");
                if channel_slider(ui, &hue, &mut state.hsv.h, 360., Channel::Hue) {
                    state.apply(self.color);
                }
                let opacity = locale.text("color-opacity", "Opacity");
                if channel_slider(
                    ui,
                    &opacity,
                    &mut state.hsv.a,
                    1.,
                    Channel::Opacity(state.last),
                ) {
                    state.apply(self.color);
                }
                hex_field(ui, locale, state, self.color);
                if let Some(rgba) = swatches(ui, locale, state.last) {
                    state.hsv = Hsva::from_rgba(rgba);
                    state.apply(self.color);
                }
            });
        if state.hsv != before || state.last != rgba {
            ui.request_rebuild();
        }
        state.last != rgba
    }
}

#[track_caller]
fn square(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    state: &mut State,
    color: &mut Color,
    focus: bool,
) {
    let hsv = state.hsv;
    let (id, changed) = ui.widget(Square {
        label: locale
            .text("color-saturation", "Saturation and brightness")
            .into_owned(),
        description: locale.color_value((hsv.s * 100.).round() as u8, (hsv.v * 100.).round() as u8),
        hue: Hsva {
            s: 1.,
            v: 1.,
            a: 1.,
            ..hsv
        }
        .rgba(),
        value: [hsv.s, hsv.v],
        height: f32::from(ui.theme().metrics.space(40)),
    });
    if focus {
        ui.set_focus(id);
    }
    if let Some([s, v]) = changed {
        state.hsv.s = s;
        state.hsv.v = v;
        state.apply(color);
    }
}

#[track_caller]
fn hex_field(ui: &mut Ui<'_>, locale: &dyn Localizer, state: &mut State, color: &mut Color) {
    let metrics = ui.theme().metrics;
    let spacing = f32::from(metrics.spacing);
    row().gap(spacing * 2.).align(Align::Center).show(ui, |ui| {
        let width = f32::from(metrics.space(7));
        let radius = f32::from(metrics.radius);
        column()
            .size(width, width)
            .shrink(0.)
            .radius(radius)
            .clip(true)
            .border(1., Color::Border)
            .show(ui, |ui| {
                Swatch {
                    rgba: state.last,
                    width: width - 2.,
                    height: width - 2.,
                    radius: 0.,
                    checker: f64::from(spacing) * 1.5,
                }
                .show(ui);
            });
        let response = text_input(locale.text("color-hex", "Hex"), &mut state.hex)
            .width(0.)
            .min_width(0.)
            .grow(1.)
            .show(ui);
        if response.changed()
            && let Some(next) = parse_hex(&state.hex)
        {
            state.hsv = Hsva::from_rgba(next);
            let typed = std::mem::take(&mut state.hex);
            state.apply(color);
            if response.focused {
                state.hex = typed;
            }
        }
        if !response.focused {
            let canonical = hex_of(state.last);
            if canonical != state.hex {
                state.hex = canonical;
                ui.request_rebuild();
            }
        }
    });
}

#[track_caller]
fn swatches(ui: &mut Ui<'_>, locale: &dyn Localizer, current: u32) -> Option<u32> {
    let metrics = ui.theme().metrics;
    let spacing = f32::from(metrics.spacing);
    grid()
        .width_full()
        .grid_columns([fr(1.); 6])
        .gap(spacing * 1.5)
        .show(ui, |ui| {
            let mut chosen = None;
            for (key, fallback, rgb) in SWATCHES {
                let label = locale.text(key, fallback);
                let color = Color::Literal(rgb);
                let rgba = (rgb << 8) | 255;
                let mut button = button_base(label.as_ref())
                    .key(key)
                    .tooltip(label.as_ref())
                    .width_full()
                    .height(metrics.space(5))
                    .min_width(0.)
                    .min_height(0.)
                    .padding(0.)
                    .radius(f32::from(metrics.radius))
                    .background(color)
                    .hover_background(color)
                    .pressed_background(color);
                if current == rgba {
                    button = button.border(2., Color::Foreground);
                }
                if button.show_children(ui, |_| {}).clicked() {
                    chosen = Some(rgba);
                }
            }
            chosen
        })
        .inner
}

/// A swatch button that opens an attached color picker.
#[must_use = "call .show(ui) to render"]
pub struct ColorWell<'a> {
    label: Cow<'a, str>,
    color: &'a mut Color,
}

pub fn color_well<'a>(label: impl Into<Cow<'a, str>>, color: &'a mut Color) -> ColorWell<'a> {
    ColorWell {
        label: label.into(),
        color,
    }
}

impl ColorWell<'_> {
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        ui.local(|| false, |open, ui| self.declare(ui, open))
    }

    fn declare(self, ui: &mut Ui<'_>, open: &mut bool) -> bool {
        let rgba = ui.theme().resolve_rgba(*self.color);
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let (anchor, response) = button_base(self.label.as_ref())
            .choice(SemanticRole::ColorWell, false)
            .aria_value(hex_of(rgba))
            .popup(SemanticPopup::Dialog, *open)
            .padding(spacing)
            .radius(f32::from(metrics.radius))
            .border(1., Color::Border)
            .background(Color::Surface)
            .shrink(0.)
            .min_height(0.)
            .show_children_id(ui, |ui| {
                Swatch {
                    rgba,
                    width: f32::from(metrics.space(9)),
                    height: f32::from(metrics.space(5)),
                    radius: spacing,
                    checker: f64::from(spacing) * 1.25,
                }
                .show(ui);
            });
        let opened = response.clicked() && !*open;
        if response.clicked() {
            *open = opened;
            ui.request_rebuild();
        }
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let panel = Portal {
            label: self.label.as_ref(),
            place: Placement {
                anchor,
                target: None,
                direction,
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                width: Some(f32::from(metrics.space(66)) + 2.),
                height_limit: f32::INFINITY,
                gap: spacing,
                margin: 8.,
            },
            role: SemanticRole::Dialog,
            motion: Motion::Quick,
            keyboard: None,
        };
        panel
            .show(ui, open, |ui| {
                let picker = ColorPicker {
                    color: self.color,
                    focus: opened,
                };
                (picker.show(ui), false)
            })
            .unwrap_or(false)
    }
}
