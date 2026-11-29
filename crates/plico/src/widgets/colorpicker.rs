//! Color picker and color well following MyGO's `ui/colorpicker.go`.
use crate::engine::{CharacterShortcuts, CollectionShortcuts};
use crate::prelude::*;
use crate::{CollectionEvent, ShaderAsset, WidgetRole, fr};

static SATURATION_VALUE: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let hue = plico.values[0].xyz;
        let saturated = mix(vec3<f32>(1.0), hue, uv.x);
        return vec4<f32>(mix(saturated, vec3<f32>(0.0), uv.y), 1.0);
    }"#,
);
static HUE_TRACK: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let h = uv.x * 6.0;
        let x = 1.0 - abs((h % 2.0) - 1.0);
        var rgb = vec3<f32>(1.0, x, 0.0);
        if h >= 1.0 && h < 2.0 { rgb = vec3<f32>(x, 1.0, 0.0); }
        if h >= 2.0 && h < 3.0 { rgb = vec3<f32>(0.0, 1.0, x); }
        if h >= 3.0 && h < 4.0 { rgb = vec3<f32>(0.0, x, 1.0); }
        if h >= 4.0 && h < 5.0 { rgb = vec3<f32>(x, 0.0, 1.0); }
        if h >= 5.0 { rgb = vec3<f32>(1.0, 0.0, x); }
        return vec4<f32>(rgb, 1.0);
    }"#,
);

static CHECKERS: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let params = plico.values[0];
        let cell = plico.values[1].x;
        let size = plico.resolution_time_scale.xy / plico.resolution_time_scale.w;
        let tile = floor(uv * size / cell);
        let paper = mix(0.8, 1.0, (tile.x + tile.y) % 2.0);
        let alpha = select(params.a, uv.x, plico.values[1].y > 0.0);
        return vec4<f32>(mix(vec3<f32>(paper), params.rgb, alpha), 1.0);
    }"#,
);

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

fn checker_values(rgba: u32, cell: f32, gradient: bool) -> [f32; 8] {
    let [r, g, b, a] = rgba.to_be_bytes().map(|v| f32::from(v) / 255.);
    [r, g, b, a, cell, f32::from(gradient), 0., 0.]
}

fn preview(cx: &mut UiContext<'_>, rgba: u32, width: f32, height: f32, radius: f32, cell: f32) {
    shader(cx, &CHECKERS)
        .width(width)
        .height(height)
        .radius(radius)
        .values(&checker_values(rgba, cell, false));
}

fn channel_slider(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut f64,
    max: f64,
    track: &ShaderAsset,
    values: &[f32],
) -> bool {
    let m = cx.theme().metrics;
    let knob = f32::from(m.space(3));
    let height = m.space(4);
    row(cx)
        .width_percent(100.)
        .height(height)
        .position(crate::Position::Relative)
        .children(|cx| {
            let width = cx
                .layout_size()
                .map_or(f32::from(m.space(60)), |size| size[0]);
            shader(cx, track)
                .absolute(0., f32::from(m.spacing) * 0.5)
                .width_percent(100.)
                .height(m.space(3))
                .radius(knob * 0.5)
                .values(values);
            let response = slider(cx, label, value, 0. ..=max)
                .unstyled()
                .grab_width(knob)
                .absolute(0., 0.)
                .width_percent(100.)
                .height(height)
                .min_height(0.)
                .response();
            let held = cx.engine.pressed_within(cx.parent);
            let grow = 1.
                + 0.2
                    * cx.animate(
                        "thumb-held",
                        f32::from(held),
                        std::time::Duration::from_millis(150),
                    );
            column(cx)
                .scale(grow, grow)
                .absolute((width - knob).max(0.) * (*value / max) as f32, 0.)
                .width(knob)
                .height(height)
                .radius(knob * 0.5)
                .background(Color::Literal(0xffffff))
                .shadow(crate::BoxShadow {
                    offset_x: 0.,
                    offset_y: 1.,
                    blur: 3.,
                    spread: 0.,
                    color: Color::Literal(0),
                    opacity: 0.3,
                })
                .semantic_hidden(true)
                .end();
            response.changed()
        })
        .inner
}

fn saturation_square(cx: &mut UiContext<'_>, hsv: &mut Hsva) {
    let m = cx.theme().metrics;
    let mut saturation = hsv.s * 100.;
    let label = cx.tr("color-saturation", "Saturation and brightness");
    cx.value_control_with(
        &label,
        &mut saturation,
        0. ..=100.,
        0.,
        WidgetRole::Slider,
        crate::FlexDirection::Row,
        |mut style| {
            style.width_percent = Some(100.);
            style.height = Some(f32::from(m.space(40)));
            style.radius = f32::from(m.radius);
            style.clip = true;
            style.control_chrome = true;
            style.layout.position = crate::Position::Relative;
            style.layout.direction = crate::Direction::Ltr;
            style.tracks_pointer_drag = true;
            style
        },
        |cx, saturation| {
            let before = *hsv;
            if (*saturation - hsv.s * 100.).abs() > 1e-9 {
                hsv.s = *saturation / 100.;
            }
            let position = cx.pointer_fraction();
            let sample = cx
                .take_pointer_release()
                .or_else(|| if cx.pressed() { position } else { None });
            if let Some([x, y]) = sample {
                hsv.s = f64::from(x.clamp(0., 1.));
                hsv.v = 1. - f64::from(y.clamp(0., 1.));
            }
            for event in cx.engine.take_collection_events(cx.parent) {
                if let CollectionEvent::Key(key) = event {
                    match key.key.as_str() {
                        "ArrowRight" => hsv.s += 0.01,
                        "ArrowLeft" => hsv.s -= 0.01,
                        "ArrowUp" => hsv.v += 0.01,
                        "ArrowDown" => hsv.v -= 0.01,
                        _ => {}
                    }
                }
            }
            hsv.s = hsv.s.clamp(0., 1.);
            hsv.v = hsv.v.clamp(0., 1.);
            *saturation = hsv.s * 100.;
            if *hsv != before {
                cx.request_rebuild();
            }
            cx.engine.collection_shortcuts.insert(
                cx.parent,
                CollectionShortcuts {
                    keys: &["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"],
                    characters: CharacterShortcuts::None,
                },
            );
            let value = cx.tr("color-brightness", "Brightness");
            cx.set_accessible_value(Some(format!(
                "{:.0}%, {value} {:.0}%",
                hsv.s * 100.,
                hsv.v * 100.
            )));
            let hue = Hsva {
                h: hsv.h,
                s: 1.,
                v: 1.,
                a: 1.,
            }
            .rgba()
            .to_be_bytes();
            let hue = hue.map(|value| f32::from(value) / 255.);
            shader(cx, &SATURATION_VALUE)
                .absolute(0., 0.)
                .width_percent(100.)
                .height_percent(100.)
                .radius(f32::from(m.radius))
                .values(&hue[..3]);
            let [width, height] = cx
                .layout_size()
                .unwrap_or([f32::from(m.space(60)), f32::from(m.space(40))]);
            let diameter = f32::from(m.spacing) * 3.5;
            column(cx)
                .absolute(
                    hsv.s as f32 * width - diameter / 2.,
                    (1. - hsv.v as f32) * height - diameter / 2.,
                )
                .width(diameter)
                .height(diameter)
                .radius(diameter / 2.)
                .border(2., Color::Literal(0xffffff))
                .shadow(crate::BoxShadow {
                    offset_x: 0.,
                    offset_y: 0.,
                    blur: 0.,
                    spread: 1.,
                    color: Color::Literal(0),
                    opacity: 0.3,
                })
                .semantic_hidden(true)
                .end();
        },
    );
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
            cx.set_accessible_value(Some(hex_of(current)));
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
