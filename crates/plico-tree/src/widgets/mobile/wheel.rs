//! Wheel pickers for `plico-tree` following MyGO `ui/mobile/wheel.go` (MIT).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use plico::{Align, CalendarDate, CalendarState, Color, Justify, TimeOfDay};
use plico_renderer::{KeyPhase, PointerPhase, SemanticNode, SemanticRole, UiEvent};

use super::spring::{AxisDrag, DragMode, DragSpring, DragStep};
use super::{Look, is_cupertino};
use crate::style::FlexDirection;
use crate::widgets::{calendar, column, row, text};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, Size, Ui, Widget,
    WidgetSpec,
};

const WHEEL_HEIGHT: f32 = 180.;
const ROW_HEIGHT: f32 = 40.;

#[derive(Default)]
struct WheelPhysics {
    spring: DragSpring,
    drag: AxisDrag,
    target_index: usize,
    commit_pending: bool,
    immediate_value: Option<usize>,
}

impl WheelPhysics {
    fn new(index: usize) -> Self {
        Self {
            spring: DragSpring::new(index as f32 * ROW_HEIGHT),
            target_index: index,
            ..Self::default()
        }
    }

    fn step(&mut self, now: Duration, reduce_motion: bool) -> bool {
        self.spring.step(
            DragSpring::STANDARD,
            now,
            self.target_index as f32 * ROW_HEIGHT,
            self.drag.dragging,
            reduce_motion,
        )
    }
}

/// Vertical wheel picker. Commits selection once the wheel comes to rest (or immediately on
/// keyboard / accessibility numeric value updates).
#[rustfmt::skip]
pub fn wheel<S: AsRef<str>>(
    ui: &mut Ui<'_>,
    label: &str,
    selected: &mut usize,
    items: &[S],
) -> bool {
    if items.is_empty() {
        return false;
    }
    let count = items.len();
    if *selected >= count {
        *selected = count - 1;
    }
    let now = ui.now();
    let reduce_motion = ui.display_preferences().reduce_motion;
    let initial = *selected;

    ui.local(
        || Rc::new(RefCell::new(WheelPhysics::new(initial))),
        |phys_rc, ui| {
            let mut changed = false;
            let offset = {
                let mut phys = phys_rc.borrow_mut();
                if let Some(val) = phys.immediate_value.take() {
                    let clamped = val.min(count - 1);
                    if *selected != clamped {
                        *selected = clamped;
                        changed = true;
                    }
                    phys.target_index = clamped;
                    phys.spring.position = clamped as f32 * ROW_HEIGHT;
                    phys.spring.velocity = 0.;
                    phys.commit_pending = false;
                    phys.spring.last_time = None;
                } else {
                    let animating = phys.step(now, reduce_motion);
                    if animating {
                        ui.request_animation_frame();
                    } else if phys.commit_pending && !phys.drag.dragging {
                        phys.commit_pending = false;
                        let clamped = phys.target_index.min(count - 1);
                        if *selected != clamped {
                            *selected = clamped;
                            changed = true;
                        }
                    } else if !phys.drag.dragging
                        && !phys.commit_pending
                        && phys.target_index != *selected
                    {
                        phys.target_index = *selected;
                        phys.spring.position = *selected as f32 * ROW_HEIGHT;
                    }
                }
                phys.spring.position
            };

            let center_index =
                ((offset / ROW_HEIGHT).round() as isize).clamp(0, count as isize - 1) as usize;
            let start = center_index.saturating_sub(2);
            let end = (center_index + 2).min(count - 1);

            let (owner, ()) = ui.widget(WheelWidget {
                label: label.to_owned(),
                count,
                value: *selected,
                physics: Rc::clone(phys_rc),
            });
            ui.with_parent(owner, |ui| {
                column().width_percent(100.).height(WHEEL_HEIGHT).align(Align::Center).justify(Justify::Center)
                    .clip(true).show(ui, |ui| {
                    for (i, item) in items.iter().enumerate().take(end + 1).skip(start) {
                        let active = i == center_index;
                        column().key(i).height(ROW_HEIGHT).align(Align::Center).justify(Justify::Center)
                            .show(ui, |ui| {
                            text(item.as_ref()).font_size(if active { 17. } else { 15. })
                                .color(if active { Color::Foreground } else { Color::Muted }).show(ui);
                        });
                    }
                });
            });
            changed
        },
    )
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Pick a calendar day with Cupertino wheels or a Material calendar.
#[rustfmt::skip]
pub fn wheel_date_picker(ui: &mut Ui<'_>, date: &mut CalendarDate, look: Look) -> bool {
    if !is_cupertino(ui, look) {
        let current = *date;
        return ui.local(
            || {
                let mut cal = CalendarState::new(current);
                cal.select(current);
                cal
            },
            |cal, ui| {
                if cal.selected() != Some(*date) {
                    *cal = CalendarState::new(*date);
                    cal.select(*date);
                }
                let resp = calendar(cal).show(ui);
                if resp.changed
                    && let Some(sel) = cal.selected()
                {
                    *date = sel;
                }
                resp.changed
            },
        );
    }
    const BASE_YEAR: u16 = 1924;
    const YEAR_COUNT: usize = 201;
    let years: Vec<String> = (0..YEAR_COUNT).map(|i| (BASE_YEAR + i as u16).to_string()).collect();
    let max_day = days_in_month(date.year(), date.month()) as usize;
    let days: Vec<String> = (1..=max_day).map(|d| d.to_string()).collect();

    let mut month_idx = date.month().saturating_sub(1) as usize;
    let mut day_idx = date.day().saturating_sub(1).min((max_day - 1) as u8) as usize;
    let mut year_idx = date.year().saturating_sub(BASE_YEAR).min((YEAR_COUNT - 1) as u16) as usize;

    let mut changed = false;
    row().gap(8.).align(Align::Center).show(ui, |ui| {
        changed |= wheel(ui, "Month", &mut month_idx, &MONTHS);
        changed |= wheel(ui, "Day", &mut day_idx, &days);
        changed |= wheel(ui, "Year", &mut year_idx, &years);
    });
    if changed {
        let year = BASE_YEAR + year_idx as u16;
        let month = (month_idx + 1) as u8;
        let day = ((day_idx + 1) as u8).min(days_in_month(year, month));
        if let Some(next) = CalendarDate::new(year, month, day) {
            *date = next;
        }
    }
    changed
}

/// Choose a time with wheels using either 12-hour or 24-hour cycle.
#[rustfmt::skip]
pub fn wheel_time_picker(ui: &mut Ui<'_>, time: &mut TimeOfDay, use_12_hour: bool) -> bool {
    let minutes: Vec<String> = (0..60).map(|m| format!("{m:02}")).collect();
    let mut minute_idx = time.minute() as usize;
    let mut changed = false;

    if use_12_hour {
        let hours: Vec<String> = (1..=12).map(|h| h.to_string()).collect();
        let mut period_idx = usize::from(time.hour() >= 12);
        let h12 = match time.hour() % 12 {
            0 => 12,
            h => h,
        };
        let mut hour_idx = (h12 - 1) as usize;
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            changed |= wheel(ui, "Hour", &mut hour_idx, &hours);
            changed |= wheel(ui, "Minute", &mut minute_idx, &minutes);
            changed |= wheel(ui, "Day period", &mut period_idx, &["AM", "PM"]);
        });
        if changed {
            let h = ((hour_idx + 1) % 12) as u8 + if period_idx == 1 { 12 } else { 0 };
            if let Some(next) = TimeOfDay::new(h, minute_idx as u8) {
                *time = next;
            }
        }
    } else {
        let hours: Vec<String> = (0..24).map(|h| format!("{h:02}")).collect();
        let mut hour_idx = time.hour() as usize;
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            changed |= wheel(ui, "Hour", &mut hour_idx, &hours);
            changed |= wheel(ui, "Minute", &mut minute_idx, &minutes);
        });
        if changed && let Some(next) = TimeOfDay::new(hour_idx as u8, minute_idx as u8) {
            *time = next;
        }
    }
    changed
}

struct WheelWidget {
    label: String,
    count: usize,
    value: usize,
    physics: Rc<RefCell<WheelPhysics>>,
}

impl WidgetSpec for WheelWidget {
    crate::widget::mount_self!();

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if crate::widget::update_fields!(w, self, label, count, value) {
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        w.physics = self.physics;
        (dirty, ())
    }
}

impl Widget for WheelWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = crate::BoxStyle {
            min_width: crate::Length::Px(72.),
            height: crate::Length::Px(WHEEL_HEIGHT),
            ..crate::BoxStyle::default()
        };
        style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = cx.layout_children(self.taffy_style(), constraints);
        Size::new(size.width.max(72.), WHEEL_HEIGHT)
    }

    crate::widget::impl_paint_children!();

    crate::widget::capabilities!(focusable = true, interactive = true);

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if !value.is_finite() || self.count == 0 {
            return EventResult::IGNORED;
        }
        let idx = (value.round() as isize).clamp(0, self.count as isize - 1) as usize;
        self.physics.borrow_mut().immediate_value = Some(idx);
        EventResult::REBUILD
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        let next = if increase {
            (self.value + 1).min(self.count.saturating_sub(1))
        } else {
            self.value.saturating_sub(1)
        };
        self.physics.borrow_mut().immediate_value = Some(next);
        EventResult::REBUILD
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Pointer(ev) => {
                let now = cx.now();
                let max_offset = (self.count.saturating_sub(1) as f32) * ROW_HEIGHT;
                let phys = &mut *self.physics.borrow_mut();
                match phys
                    .drag
                    .pointer_step(ev, now, &mut phys.spring, -1., DragMode::Wheel)
                {
                    DragStep::Respond(reply) => {
                        if ev.phase == PointerPhase::Down && reply.handled {
                            cx.focus_self();
                        }
                        return reply;
                    }
                    DragStep::Move(offset) => phys.spring.position = offset.clamp(0., max_offset),
                    DragStep::Release(v) => {
                        let projected = (phys.spring.position + v * 0.25).clamp(0., max_offset);
                        phys.target_index = ((projected / ROW_HEIGHT).round() as usize)
                            .min(self.count.saturating_sub(1));
                        phys.commit_pending = true;
                    }
                    DragStep::Cancel => {}
                    DragStep::Tap => return EventResult::IGNORED,
                }
                EventResult::REBUILD
            }
            UiEvent::Key(ev)
                if cx.focused() && ev.phase == KeyPhase::Down && ev.modifiers.is_empty() =>
            {
                match ev.key.as_str() {
                    "ArrowDown" | "ArrowRight" => self.step_numeric_value(true),
                    "ArrowUp" | "ArrowLeft" => self.step_numeric_value(false),
                    "Home" => self.set_numeric_value(0.),
                    "End" => self.set_numeric_value((self.count.saturating_sub(1)) as f64),
                    _ => EventResult::IGNORED,
                }
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Slider;
        node.label = Some(self.label.clone());
        node.numeric_value = Some(self.value as f64);
        node.min_numeric_value = Some(0.);
        node.max_numeric_value = Some((self.count.saturating_sub(1)) as f64);
        node.numeric_value_step = Some(1.);
    }
}
