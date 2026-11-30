use crate::WidgetRole;
use crate::prelude::*;

/// A row of `max` stars, `*value` of them filled (MyGO `Rating`).
///
/// A click on a star sets the rating to that star, and a click on the
/// already-set star clears it to zero, as MyGO does. The whole rating is one
/// slider focus stop: arrows change it by one, Home clears it and End chooses
/// the maximum. Hovering previews the stars that a click would choose. Values
/// above `max` are clamped; zero means no rating. Returns whether the value
/// changed this frame.
///
/// ```text
/// if rating(cx, &mut stars, 5) { save(); }
/// ```
pub fn rating(cx: &mut UiContext, value: &mut u8, max: u8) -> bool {
    rating_labeled(cx, "Rating", value, max)
}

/// [`rating`] with an application-specific accessible name.
pub fn rating_labeled(cx: &mut UiContext, label: &str, value: &mut u8, max: u8) -> bool {
    let before = *value;
    let metrics = cx.theme().metrics;
    let star = f32::from(metrics.font_size) * 1.25;
    let gap = f32::from(metrics.spacing) * 0.5;
    let width = f32::from(max) * star + f32::from(max.saturating_sub(1)) * gap;
    let direction = cx.inherited.layout.direction;
    let mut numeric = f64::from(before.min(max));
    cx.value_control_with(
        label,
        &mut numeric,
        0. ..=f64::from(max),
        1.,
        WidgetRole::Slider,
        FlexDirection::Row,
        |mut style| {
            style.layout.direction = direction;
            style.width = Some(width);
            style.height = Some(star);
            style.min_height = Some(star);
            style.gap = gap;
            style.radius = f32::from(metrics.radius);
            style.shrink = 0.;
            style
        },
        |cx, current| {
            let mut hovered = None;
            for number in 1..=max {
                let star_hit = button_base(cx, format!("{number} of {max} stars"))
                    .key(number as u64)
                    .width(star)
                    .height(star)
                    .shrink(0.)
                    .padding(0.)
                    .tab_stop(false)
                    .semantic_hidden(true)
                    .children(|_| ())
                    .response;
                if star_hit.hovered() {
                    hovered = Some(number);
                }
                if star_hit.clicked() {
                    let target = f64::from(number);
                    *current = if *current == target { 0. } else { target };
                }
            }
            let shown = hovered.unwrap_or(*current as u8);
            let opacity = if hovered.is_some() { 0.6 } else { 1. };
            let mut face = crate::drawing::Drawing::default();
            for index in 0..max {
                let physical = if direction == Direction::Rtl {
                    max - 1 - index
                } else {
                    index
                };
                let path = rating_star(
                    f64::from(f32::from(physical) * (star + gap)),
                    f64::from(star),
                );
                if index < shown {
                    face.fill_with_opacity(path, Color::Warning, opacity);
                } else {
                    face.stroke(path, Color::Muted, 1.2);
                }
            }
            cx.draw(face);
        },
    );
    *value = numeric as u8;
    *value != before
}

// MyGO ui/indicators.go::starPath at 74c3f26d8725e839a611e7ce0ef38388a906db20,
// MIT; see licenses/MyGo-MIT.txt.
fn rating_star(left: f64, size: f64) -> crate::drawing::BezPath {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut path = crate::drawing::BezPath::with_capacity(11);
    for index in 0..10 {
        let radius = size * if index % 2 == 0 { 0.48 } else { 0.2 };
        let angle = f64::from(index) * PI / 5. - FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
        let point = (left + size * 0.5 + radius * cos, size * 0.54 + radius * sin);
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.close_path();
    path
}
