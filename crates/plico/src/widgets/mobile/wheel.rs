//! MyGO ui/mobile/wheel.go (MIT, 2b2ff53d).
use super::{
    Look,
    drag::{DragAxis, DragBounds, DragMotion},
};
use crate::{CalendarState, WidgetRole, prelude::*};
use std::borrow::Cow;

const ROW: f32 = 36.;
const HEIGHT: f32 = 5. * ROW;

#[derive(Clone, Copy, PartialEq)]
struct WheelState {
    value: usize,
    ticked: usize,
    target: f32,
    motion: DragMotion,
}

/// Choose an item by spinning the wheel. Selection changes once the wheel settles.
#[component]
pub fn wheel(
    cx: &mut UiContext,
    label: &str,
    value: &mut usize,
    items: &[impl AsRef<str>],
) -> bool {
    wheel_with(cx, label, value, items.len(), |i| {
        Cow::Borrowed(items[i].as_ref())
    })
}

#[component]
fn wheel_with<'a>(
    cx: &mut UiContext,
    label: &str,
    value: &mut usize,
    count: usize,
    item: impl Fn(usize) -> Cow<'a, str>,
) -> bool {
    let max = count.saturating_sub(1);
    if count != 0 {
        *value = (*value).min(max);
    }
    let mut numeric = (*value).min(max) as f64;
    let result = cx.value_control_with(
        label,
        &mut numeric,
        0. ..=max as f64,
        1.,
        WidgetRole::Slider,
        FlexDirection::Column,
        |mut s| {
            s.width_percent = Some(100.);
            s.height = Some(HEIGHT);
            s.shrink = 0.;
            s.clip = true;
            s.tracks_pointer_drag = true;
            s
        },
        |cx, current| {
            if count == 0 {
                return;
            }
            let index = *current as usize;
            let offset = -(index as f32) * ROW;
            let local = cx.state(|| WheelState {
                value: index,
                ticked: index,
                target: offset,
                motion: DragMotion::default(),
            });
            let mut s = local.get();
            if s.value != index {
                s.value = index;
                s.ticked = index;
                s.target = offset;
                s.motion.reset(offset);
            }
            let shown = s.motion.update(
                cx,
                DragAxis::Vertical,
                &mut s.target,
                [-(max as f32) * ROW, 0.],
                DragBounds::Elastic(HEIGHT),
                |projected| -((-projected / ROW - 0.5).ceil().clamp(0., max as f32)) * ROW,
            );
            let center = (-shown / ROW + 0.5).floor().clamp(0., max as f32) as usize;
            if center != s.ticked {
                s.ticked = center;
                cx.haptic(crate::HapticFeedback::Selection);
            }
            column(cx)
                .position(Position::Absolute)
                .inset_left(4.)
                .inset_right(4.)
                .inset_top(2. * ROW)
                .height(ROW)
                .radius(8.)
                .background(Color::Panel)
                .children(|_| {});
            for i in center.saturating_sub(4)..=center.saturating_add(4).min(max) {
                let distance = (-shown / ROW - i as f32).abs();
                row(cx)
                    .key(i as u64)
                    .absolute(0., 2. * ROW + i as f32 * ROW)
                    .translate(0., shown)
                    .width_percent(100.)
                    .height(ROW)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .opacity((1. - distance * 0.35).max(0.2))
                    .children(|cx| {
                        text(cx, item(i)).no_wrap();
                    });
            }
            if s.motion.at_rest() {
                s.value = center;
                *current = center as f64;
            }
            local.commit(s);
        },
    );
    if count > 0 {
        *value = numeric as usize;
    }
    result.changed()
}

#[component]
fn part<'a>(
    cx: &mut UiContext,
    grow: f32,
    label: &str,
    index: &mut usize,
    count: usize,
    item: impl Fn(usize) -> Cow<'a, str>,
) -> bool {
    column(cx)
        .grow(grow)
        .flex_basis(0.)
        .min_width(0.)
        .children(|cx| wheel_with(cx, label, index, count, item))
        .inner
}

/// Hour/minute wheels, with day periods when requested by the inherited localizer.
#[component]
pub fn wheel_time_picker(cx: &mut UiContext, value: &mut TimeOfDay) -> bool {
    let localizer = cx.localizer();
    let periods = localizer.time_input_format().day_periods;
    let h = usize::from(value.hour());
    let mut hour = if periods.is_some() { (h + 11) % 12 } else { h };
    let mut minute = usize::from(value.minute());
    let mut pm = usize::from(h >= 12);
    let changed = row(cx)
        .width_percent(100.)
        .align(Align::Center)
        .gap(4)
        .children(|cx| {
            let mut changed = part(
                cx,
                1.,
                &cx.tr("wheel-hour", "Hour"),
                &mut hour,
                if periods.is_some() { 12 } else { 24 },
                |i| {
                    if periods.is_some() {
                        (i + 1).to_string().into()
                    } else {
                        format!("{i:02}").into()
                    }
                },
            );
            changed |= part(
                cx,
                1.,
                &cx.tr("wheel-minute", "Minute"),
                &mut minute,
                60,
                |i| format!("{i:02}").into(),
            );
            if let Some(p) = &periods {
                changed |= part(
                    cx,
                    1.,
                    &cx.tr("wheel-day-period", "Day period"),
                    &mut pm,
                    2,
                    |i| Cow::Borrowed(if i == 0 { &p.am } else { &p.pm }),
                );
            }
            changed
        })
        .inner;
    if changed {
        if periods.is_some() {
            hour = (hour + 1) % 12 + 12 * pm;
        }
        *value = TimeOfDay::new(hour as u8, minute as u8).expect("wheel indices form a time");
    }
    changed
}

/// Cupertino month/day/year wheels, or the Material month calendar.
#[component]
pub fn wheel_date_picker(cx: &mut UiContext, value: &mut CalendarDate, look: Look) -> bool {
    if look.resolve(cx) == Look::Material {
        let local = cx.state(|| CalendarState::new(*value).with_selected(*value));
        let mut state = local.get();
        if state.selected() != Some(*value) {
            state = CalendarState::new(*value).with_selected(*value);
        }
        let response = calendar(cx, &mut state, cx.localizer().week_start());
        if let Some(day) = state.selected() {
            *value = day;
        }
        local.commit(state);
        return response.changed();
    }
    let localizer = cx.localizer();
    let year0 = value.year().saturating_sub(100).max(1);
    let last = value.year().saturating_add(100).min(9999);
    let mut month = usize::from(value.month() - 1);
    let mut day = usize::from(value.day() - 1);
    let mut year = usize::from(value.year() - year0);
    let changed = row(cx)
        .width_percent(100.)
        .align(Align::Center)
        .gap(4)
        .children(|cx| {
            let mut changed = part(
                cx,
                2.,
                &cx.tr("wheel-month", "Month"),
                &mut month,
                12,
                |i| localizer.month_name(CalendarDate::new(2000, i as u8 + 1, 1).unwrap()),
            );
            changed |= part(
                cx,
                1.,
                &cx.tr("wheel-day", "Day"),
                &mut day,
                usize::from(value.last_of_month().day()),
                |i| (i + 1).to_string().into(),
            );
            changed |= part(
                cx,
                1.,
                &cx.tr("wheel-year", "Year"),
                &mut year,
                usize::from(last - year0) + 1,
                |i| (usize::from(year0) + i).to_string().into(),
            );
            changed
        })
        .inner;
    if changed {
        let (y, m) = (year0 + year as u16, month as u8 + 1);
        *value = CalendarDate::new(y, m, (day as u8 + 1).min(CalendarDate::days_in_month(y, m)))
            .unwrap();
    }
    changed
}
