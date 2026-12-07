//! Color picker and color well following MyGO's `ui/colorpicker.go`.
mod channels;
use crate::prelude::*;
use crate::{WidgetRole, fr};
use channels::{CHECKERS, HUE_TRACK, channel_slider, checker_values, preview, saturation_square};

use crate::color_edit::{Hsva, SWATCHES, hex_of, parse_hex};

/// The picker's transient memory per declaration: its hue while the color is
/// a gray, and the color it last set or saw. It never enters checkpoints.
#[derive(Clone, Debug, Default, PartialEq)]
struct PickerEntry {
    hsv: Hsva,
    last: u32,
    hex: String,
}

impl PickerEntry {
    fn new(rgba: u32) -> Self {
        Self {
            hsv: Hsva::from_rgba(rgba),
            last: rgba,
            hex: hex_of(rgba),
        }
    }

    fn apply(&mut self, color: &mut Color) {
        let rgba = self.hsv.rgba();
        if self.last != rgba {
            let [r, g, b, a] = rgba.to_be_bytes();
            *color = Color::rgba(r, g, b, a);
            self.last = rgba;
        }
        self.hex = hex_of(rgba);
    }
}

/// Edit a color using saturation, brightness, hue, opacity, a hex field and
/// named swatches. Theme tokens become concrete colors after an edit.
#[track_caller]
pub fn color_picker(cx: &mut UiContext, color: &mut Color) -> bool {
    let m = cx.theme().metrics;
    let before = cx.theme().resolve_rgba(*color);
    let state = cx.state(|| PickerEntry::new(before));
    let mut entry = state.get();
    if entry.last != before {
        entry = PickerEntry::new(before);
    }

    let locale = cx.localizer();
    column(cx)
        .width(m.space(60))
        .shrink(0.)
        .gap(f32::from(m.spacing) * 2.5)
        .children(|cx| {
            let previous = entry.hsv;
            saturation_square(cx, &mut entry.hsv);
            if entry.hsv != previous {
                entry.apply(color);
            }
            let hue = locale.text("color-hue", "Hue");
            if channel_slider(cx, &hue, &mut entry.hsv.h, 360., &HUE_TRACK, &[]) {
                entry.apply(color);
            }
            let opacity = locale.text("color-opacity", "Opacity");
            let cell = f32::from(m.spacing) * 1.5;
            let values = checker_values(entry.hsv.rgba(), cell, true);
            if channel_slider(cx, &opacity, &mut entry.hsv.a, 1., &CHECKERS, &values) {
                entry.apply(color);
            }

            row(cx).gap(m.space(2)).align(Align::Center).children(|cx| {
                let label = locale.text("color-hex", "Hex");
                column(cx)
                    .width(m.space(7))
                    .height(m.space(7))
                    .radius(f32::from(m.radius))
                    .shrink(0.)
                    .clip(true)
                    .border(1., Color::Border)
                    .children(|cx| {
                        preview(
                            cx,
                            entry.last,
                            f32::from(m.space(7)) - 2.,
                            f32::from(m.space(7)) - 2.,
                            0.,
                            cell,
                        )
                    });
                let response = cx
                    .text_input_string(label.as_ref(), &mut entry.hex)
                    .width(0.)
                    .min_width(0.)
                    .grow(1.)
                    .response();
                if response.changed()
                    && let Some(next) = parse_hex(&entry.hex)
                {
                    entry.hsv = Hsva::from_rgba(next);
                    let typed = std::mem::take(&mut entry.hex);
                    entry.apply(color);
                    if response.focused() {
                        entry.hex = typed;
                    }
                }
                if !response.focused() {
                    let canonical = hex_of(entry.last);
                    if entry.hex != canonical {
                        entry.hex = canonical;
                        cx.request_rebuild();
                    }
                }
            });

            grid(cx)
                .width_percent(100.)
                .grid_columns([fr(1.); 6])
                .gap(f32::from(m.spacing) * 1.5)
                .children(|cx| {
                    for (id, fallback, swatch) in SWATCHES {
                        let name = locale.text(id, fallback);
                        let rgba = (swatch << 8) | 255;
                        let clicked = tooltip(cx, name.as_ref())
                            .children(|cx| {
                                let mut button = button_base(cx, name.as_ref())
                                    .width_percent(100.)
                                    .height(m.space(5))
                                    .min_width(0.)
                                    .min_height(0.)
                                    .padding(0.)
                                    .radius(f32::from(m.radius))
                                    .background(Color::Literal(swatch))
                                    .hover_background(Color::Literal(swatch))
                                    .pressed_background(Color::Literal(swatch));
                                if entry.last == rgba {
                                    button = button.border(2., Color::Foreground);
                                }
                                button.children(|_cx| {}).clicked()
                            })
                            .inner;
                        if clicked {
                            entry.hsv = Hsva::from_rgba(rgba);
                            entry.apply(color);
                        }
                    }
                });
        });
    let changed = before != entry.last;
    state.set(entry);
    if changed {
        cx.request_rebuild();
    }
    changed
}

/// An anchored color well. Click, Enter or Space opens the picker. Escape
/// or clicking outside dismisses it.
#[track_caller]
pub fn color_well(cx: &mut UiContext, label: &str, color: &mut Color, open: &mut bool) -> bool {
    let m = cx.theme().metrics;
    let current = cx.theme().resolve_rgba(*color);
    let state = cx.state(PopoverState::default);
    let mut popup = state.get();
    if *open != popup.is_open() {
        if *open {
            popup.open();
        } else {
            popup.close();
        }
    }
    if cx.inherited.disabled {
        popup.close();
    }
    let key = cx.engine.auto_key(cx.parent);
    let anchor = cx.anchor_token(key);
    let trigger = button_base(cx, label)
        .key(key)
        .anchored(anchor)
        .padding(m.space(1))
        .radius(f32::from(m.radius))
        .background(Color::Surface)
        .border(1., Color::Border)
        .min_height(0.)
        .expanded(popup.is_open())
        .semantic_role(WidgetRole::ColorWell)
        .children(|cx| {
            let hex = hex_of(current);
            cx.engine.set_accessibility_metadata(
                cx.parent,
                crate::AccessibilityMetadata {
                    description: Some(hex.clone()),
                    ..Default::default()
                },
            );
            cx.set_accessible_value(Some(hex));
            preview(
                cx,
                current,
                f32::from(m.space(9)),
                f32::from(m.space(5)),
                f32::from(m.spacing),
                f32::from(m.spacing) * 1.25,
            );
        });
    if trigger.clicked() {
        if popup.is_open() {
            popup.close();
        } else {
            popup.open();
        }
    }
    let changed = cx
        .modal(&mut popup)
        .anchored(anchor)
        .panel_padding(f32::from(m.space(3)))
        .title(label)
        .width(f32::from(m.space(66)) + 2.)
        .header(false)
        .children(|cx| color_picker(cx, color))
        .inner
        .unwrap_or(false);
    *open = popup.is_open();
    state.set(popup);
    changed
}
