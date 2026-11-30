//! Color picker and color well following MyGO's `ui/colorpicker.go`.
mod channels;
use crate::prelude::*;
use crate::{WidgetRole, fr};
use channels::{CHECKERS, HUE_TRACK, channel_slider, checker_values, preview, saturation_square};

/// The colors a picker offers, named for assistive technology (MyGO's
/// swatch list).
const SWATCHES: [(&str, &str, u32); 12] = [
    ("color-swatch-red", "Red", 0xef4444),
    ("color-swatch-orange", "Orange", 0xf97316),
    ("color-swatch-yellow", "Yellow", 0xeab308),
    ("color-swatch-green", "Green", 0x22c55e),
    ("color-swatch-teal", "Teal", 0x14b8a6),
    ("color-swatch-blue", "Blue", 0x3b82f6),
    ("color-swatch-indigo", "Indigo", 0x6366f1),
    ("color-swatch-purple", "Purple", 0xa855f7),
    ("color-swatch-pink", "Pink", 0xec4899),
    ("color-swatch-brown", "Brown", 0x92400e),
    ("color-swatch-gray", "Gray", 0x71717a),
    ("color-swatch-black", "Black", 0x000000),
];

/// A color as hue (0..360), saturation, brightness and opacity (0..1). MyGO keeps the
/// hue of grays so the picker does not forget it; this type does the same.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hsva {
    h: f64,
    s: f64,
    v: f64,
    a: f64,
}

impl Hsva {
    fn from_rgba(rgba: u32) -> Self {
        let [r, g, b, a] = rgba.to_be_bytes().map(|v| f64::from(v) / 255.);
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let delta = high - low;
        let mut hue = if delta == 0. {
            0.
        } else if high == r {
            60. * ((g - b) / delta).rem_euclid(6.)
        } else if high == g {
            60. * ((b - r) / delta + 2.)
        } else {
            60. * ((r - g) / delta + 4.)
        };
        if hue < 0. {
            hue += 360.;
        }
        let saturation = if high > 0. { delta / high } else { 0. };
        Self {
            h: hue,
            s: saturation,
            v: high,
            a,
        }
    }

    fn rgba(self) -> u32 {
        let chroma = self.v * self.s;
        let h = self.h.rem_euclid(360.) / 60.;
        let x = chroma * (1. - (h.rem_euclid(2.) - 1.).abs());
        let (r, g, b) = match h {
            h if h < 1. => (chroma, x, 0.),
            h if h < 2. => (x, chroma, 0.),
            h if h < 3. => (0., chroma, x),
            h if h < 4. => (0., x, chroma),
            h if h < 5. => (x, 0., chroma),
            _ => (chroma, 0., x),
        };
        let m = self.v - chroma;
        u32::from_be_bytes([
            channel(r + m),
            channel(g + m),
            channel(b + m),
            channel(self.a),
        ])
    }
}

fn channel(value: f64) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

/// The picker's transient memory per declaration: its hue while the color is
/// a gray, and the color it last set or saw. It never enters checkpoints.
#[derive(Clone, Debug, Default, PartialEq)]
struct PickerEntry {
    hsv: Hsva,
    last: u32,
    hex: String,
}

fn hex_of(rgba: u32) -> String {
    if rgba & 255 == 255 {
        format!("#{:06x}", rgba >> 8)
    } else {
        format!("#{rgba:08x}")
    }
}

fn parse_hex(value: &str) -> Option<u32> {
    let value = value.trim();
    let value = value.strip_prefix('#').unwrap_or(value);
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let digits = u32::from_str_radix(value, 16).ok()?;
    match value.len() {
        3 | 4 => {
            let rgba = if value.len() == 3 {
                (digits << 4) | 15
            } else {
                digits
            };
            let expanded = [12, 8, 4, 0].map(|shift| ((rgba >> shift) & 15) as u8 * 17);
            Some(u32::from_be_bytes(expanded))
        }
        6 => Some((digits << 8) | 255),
        8 => Some(digits),
        _ => None,
    }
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
