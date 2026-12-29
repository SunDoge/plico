//! Wheel pickers for `plico-tree` following MyGO `ui/mobile/wheel.go` (MIT).

use std::{cell::RefCell, rc::Rc};

use crate::widget::prelude::*;
use plico::{CalendarDate, CalendarState, Color, TimeOfDay};

use super::spring::{DragMode, DragSpring, DragStep};
use super::{Look, is_cupertino};
use crate::{
    style::FlexDirection,
    widgets::{calendar, column, control_row, text},
};

const WHEEL_HEIGHT: f32 = 180.;
const ROW_HEIGHT: f32 = 40.;

#[derive(Default)]
struct WheelPhysics {
    spring: DragSpring,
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
            reduce_motion,
        )
    }
}

/// Vertical wheel picker. Commits selection once the wheel comes to rest (or immediately on
/// keyboard / accessibility numeric value updates).
pub fn wheel<S: AsRef<str>>(
    ui: &mut Ui<'_>,
    label: &str,
    selected: &mut usize,
    items: &[S],
) -> bool {
    wheel_rows(ui, label, selected, items.len(), &|i| {
        Cow::Borrowed(items[i].as_ref())
    })
}

// Format only the visible labels. Dates, times and arbitrary slices share
// the same selection, spring, and accessibility implementation.
#[rustfmt::skip]
fn wheel_rows<'a>(
    ui: &mut Ui<'_>,
    label: &str,
    selected: &mut usize,
    count: usize,
    item: &dyn Fn(usize) -> Cow<'a, str>,
) -> bool {
    if count == 0 {
        return false;
    }
    if *selected >= count {
        *selected = count - 1;
    }
    let now = ui.now();
    let reduce_motion = ui.reduced_motion();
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
                    } else if phys.commit_pending && !phys.spring.dragging {
                        phys.commit_pending = false;
                        let clamped = phys.target_index.min(count - 1);
                        if *selected != clamped {
                            *selected = clamped;
                            changed = true;
                        }
                    } else if !phys.spring.dragging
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
                column().size(FULL, WHEEL_HEIGHT).center().clip(true).show(ui, |ui| {
                    for i in start..=end {
                        let active = i == center_index;
                        column().key(i).height(ROW_HEIGHT).center().child(
                            text(item(i)).font_size(if active { 17. } else { 15. })
                                .color(if active { Color::Foreground } else { Color::Muted }),
                        ).show(ui);
                    }
                });
            });
            changed
        },
    )
}

/// Pick a calendar day with Cupertino wheels or a Material calendar.
#[rustfmt::skip]
pub fn wheel_date_picker(ui: &mut Ui<'_>, date: &mut CalendarDate, look: Look) -> bool {
    if !is_cupertino(ui, look) {
        let current = *date;
        return ui.local(
            || CalendarState::new(current).with_selected(current),
            |cal, ui| {
                if cal.selected() != Some(*date) {
                    *cal = CalendarState::new(*date).with_selected(*date);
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
    let catalog = ui.inherited_localizer();
    let locale = catalog.as_deref().unwrap_or_else(|| plico::english());
    let max_day = CalendarDate::days_in_month(date.year(), date.month()) as usize;
    let month_name = |i| locale.month_name(CalendarDate::new(date.year(), i as u8 + 1, 1).unwrap());

    let mut month_idx = date.month().saturating_sub(1) as usize;
    let mut day_idx = date.day().saturating_sub(1).min((max_day - 1) as u8) as usize;
    let mut year_idx = date.year().saturating_sub(BASE_YEAR).min((YEAR_COUNT - 1) as u16) as usize;

    let mut changed = false;
    control_row(8.).show(ui, |ui| {
        changed |= wheel_rows(ui, "Month", &mut month_idx, 12, &month_name);
        changed |= wheel_rows(ui, "Day", &mut day_idx, max_day, &|i| {
            (i + 1).to_string().into()
        });
        changed |= wheel_rows(ui, "Year", &mut year_idx, YEAR_COUNT, &|i| {
            (BASE_YEAR + i as u16).to_string().into()
        });
    });
    if changed {
        let year = BASE_YEAR + year_idx as u16;
        let month = (month_idx + 1) as u8;
        let day = ((day_idx + 1) as u8).min(CalendarDate::days_in_month(year, month));
        if let Some(next) = CalendarDate::new(year, month, day) {
            *date = next;
        }
    }
    changed
}

/// Choose a time with wheels using either 12-hour or 24-hour cycle.
#[rustfmt::skip]
pub fn wheel_time_picker(ui: &mut Ui<'_>, time: &mut TimeOfDay, use_12_hour: bool) -> bool {
    let mut hour = time.hour() as usize;
    let mut minute = time.minute() as usize;
    let mut period = hour / 12;
    if use_12_hour {
        hour = (hour + 11) % 12;
    }
    let padded = |i| Cow::Owned(format!("{i:02}"));
    let mut changed = false;
    control_row(8.).show(ui, |ui| {
        changed |= if use_12_hour {
            wheel_rows(ui, "Hour", &mut hour, 12, &|i| (i + 1).to_string().into())
        } else {
            wheel_rows(ui, "Hour", &mut hour, 24, &padded)
        };
        changed |= wheel_rows(ui, "Minute", &mut minute, 60, &padded);
        if use_12_hour {
            changed |= wheel(ui, "Day period", &mut period, &["AM", "PM"]);
        }
    });
    if changed {
        if use_12_hour {
            hour = (hour + 1) % 12 + period * 12;
        }
        if let Some(next) = TimeOfDay::new(hour as u8, minute as u8) {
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
    retain_fields!(Self {
        PAINT_ACCESS => label, count, value;
        SYNC => physics;
    });
}

impl Widget for WheelWidget {
    fn taffy_style(&self) -> taffy::Style {
        let style = BoxStyle::default().min_width(72.).height(WHEEL_HEIGHT);
        style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = cx.layout_children(self.taffy_style(), constraints);
        Size::new(size.width.max(72.), WHEEL_HEIGHT)
    }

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
                match phys.spring.pointer_step(ev, now, -1., DragMode::Wheel) {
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
            UiEvent::Key(ev) if cx.focused() && ev.is_plain_press() => match ev.key.as_str() {
                "ArrowDown" | "ArrowRight" => self.step_numeric_value(true),
                "ArrowUp" | "ArrowLeft" => self.step_numeric_value(false),
                "Home" => self.set_numeric_value(0.),
                "End" => self.set_numeric_value((self.count.saturating_sub(1)) as f64),
                _ => EventResult::IGNORED,
            },
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Slider, &self.label);
        node.set_numeric_range(
            self.value as f64,
            0. ..=(self.count.saturating_sub(1)) as f64,
            Some(1.),
        );
    }
}
