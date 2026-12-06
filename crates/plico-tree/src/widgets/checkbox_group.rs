//! Select-all checkboxes follow MyGO ui/feedback.go at
//! e577a4d76f94326295a74b8d543c10faebe784f0 (third_party/mygo-LICENSE).
use std::hash::Hash;

use crate::{
    CheckState, Key, Ui,
    widgets::{checkbox, column},
};

/// A controlled group member with stable business identity.
pub struct CheckboxGroupItem<'a> {
    key: Key,
    label: &'a str,
    value: &'a mut bool,
}

impl<'a> CheckboxGroupItem<'a> {
    pub fn new(key: impl Hash, label: &'a str, value: &'a mut bool) -> Self {
        Self {
            key: Key::of(key),
            label,
            value,
        }
    }
}

/// Render a select-all checkbox and its labelled group. Returns whether the header was activated.
#[track_caller]
#[rustfmt::skip]
pub fn checkbox_group(ui: &mut Ui<'_>, label: &str, items: &mut [CheckboxGroupItem<'_>]) -> bool {
    let checked = items.iter().filter(|item| *item.value).count();
    let mut state = if checked == 0 {
        CheckState::Off
    } else if checked == items.len() { CheckState::On } else { CheckState::Mixed };
    let metrics = ui.theme().metrics;
    let gap = f32::from(metrics.space(2));
    ui.scope(|ui| {
        column().gap(gap).shrink(0.).show(ui, |ui| {
            let changed = checkbox(label, &mut state).disabled(items.is_empty()).show(ui).changed();
            if changed {
                for item in &mut *items {
                    *item.value = state == CheckState::On;
                }
            }
            column().gap(gap).padding_left(f32::from(metrics.space(6))).group(label).show(ui, |ui| {
                for item in items {
                    if checkbox(item.label, &mut *item.value).key(item.key).show(ui).changed() {
                        ui.request_rebuild();
                    }
                }
            });
            changed
        }).inner
    })
}
