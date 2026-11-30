use super::Hsva;
use crate::engine::{CharacterShortcuts, CollectionShortcuts};
use crate::prelude::*;
use crate::{CollectionEvent, ShaderAsset, WidgetRole};

static SATURATION_VALUE: ShaderAsset = ShaderAsset::new(
    r#"fn plico_effect(uv: vec2<f32>) -> vec4<f32> {
        let hue = plico.values[0].xyz;
        let saturated = mix(vec3<f32>(1.0), hue, uv.x);
        return vec4<f32>(mix(saturated, vec3<f32>(0.0), uv.y), 1.0);
    }"#,
);
pub(super) static HUE_TRACK: ShaderAsset = ShaderAsset::new(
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

pub(super) static CHECKERS: ShaderAsset = ShaderAsset::new(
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

pub(super) fn checker_values(rgba: u32, cell: f32, gradient: bool) -> [f32; 8] {
    let [r, g, b, a] = rgba.to_be_bytes().map(|v| f32::from(v) / 255.);
    [r, g, b, a, cell, f32::from(gradient), 0., 0.]
}

pub(super) fn preview(
    cx: &mut UiContext<'_>,
    rgba: u32,
    width: f32,
    height: f32,
    radius: f32,
    cell: f32,
) {
    shader(cx, &CHECKERS)
        .width(width)
        .height(height)
        .radius(radius)
        .values(&checker_values(rgba, cell, false));
}

pub(super) fn channel_slider(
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
        .direction(Direction::Ltr)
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
            let response = slider_base(cx, label, value, 0. ..=max)
                .padding_x(knob * 0.5)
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

pub(super) fn saturation_square(cx: &mut UiContext<'_>, hsv: &mut Hsva) {
    let m = cx.theme().metrics;
    let reported_saturation = (hsv.s * 100.).round();
    let mut saturation = reported_saturation;
    let label = cx.tr("color-saturation", "Saturation and brightness");
    cx.value_control_with(
        &label,
        &mut saturation,
        0. ..=100.,
        1.,
        WidgetRole::Slider,
        crate::FlexDirection::Row,
        |mut style| {
            style.width_percent = Some(100.);
            style.height = Some(f32::from(m.space(40)));
            style.radius = f32::from(m.radius);
            style.clip = true;
            style.control_chrome = true;
            style.cursor = Some(crate::CursorStyle::Crosshair);
            style.layout.position = crate::Position::Relative;
            style.layout.direction = crate::Direction::Ltr;
            style.tracks_pointer_drag = true;
            style
        },
        |cx, saturation| {
            let before = *hsv;
            if *saturation != reported_saturation {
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
            *saturation = (hsv.s * 100.).round();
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
            cx.set_accessible_value(Some(
                cx.localizer()
                    .color_value(*saturation as u8, (hsv.v * 100.).round() as u8),
            ));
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
