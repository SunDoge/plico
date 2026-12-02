//! CheckboxState and CheckboxGroup follow MyGO ui/base.go and ui/feedback.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{CheckState, CheckboxIndicator, Key, Toggle, UiContext, WidgetRole, prelude::*};
use std::borrow::Cow;

/// A checkbox with Off, On and Mixed states. Clicking Mixed selects it.
pub fn checkbox_state<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    state: &'t mut CheckState,
) -> Toggle<'u, 'e, 't> {
    cx.mixed_checkbox(label.into(), state, true)
}

/// An unstyled checkbox that exposes Off, On and Mixed to assistive technology.
pub fn checkbox_state_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    state: &'t mut CheckState,
) -> Toggle<'u, 'e, 't> {
    cx.mixed_checkbox(label.into(), state, false)
}

/// A square checkbox for a separately laid-out label, such as a list marker.
pub fn checkbox_indicator<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    checked: bool,
    size: f32,
) -> CheckboxIndicator<'u, 'e, 't> {
    cx.checkbox_indicator(label.into(), checked, size)
}

/// A group member with stable business identity and its controlled value.
pub struct CheckboxGroupItem<'a> {
    key: Key,
    label: &'a str,
    value: &'a mut bool,
}

impl<'a> CheckboxGroupItem<'a> {
    pub fn new(key: impl Into<Key>, label: &'a str, value: &'a mut bool) -> Self {
        Self {
            key: key.into(),
            label,
            value,
        }
    }
}

/// A select-all checkbox above indented members. The header is Mixed when
/// some members are checked. Returns whether the header was activated.
#[component]
#[rustfmt::skip]
pub fn checkbox_group(
    cx: &mut UiContext<'_>,
    label: &str,
    items: &mut [CheckboxGroupItem<'_>],
) -> bool {
    let metrics = cx.theme().metrics;
    let inset = crate::Edges::logical(cx.direction(), px(0.), px(0.), px(0.), px(f32::from(metrics.space(6))));
    let checked = items.iter().filter(|item| *item.value).count();
    let mut state = if checked == 0 {
        CheckState::Off
    } else if checked == items.len() { CheckState::On } else { CheckState::Mixed };
    column(cx).gap(metrics.space(2)).shrink(0.).children(|cx| {
        let changed = checkbox_state(cx, label, &mut state).changed();
        if changed {
            for item in &mut *items {
                *item.value = state == CheckState::On;
            }
        }
        column(cx).gap(metrics.space(2)).padding_edges(inset).semantic_role(WidgetRole::Group).semantic_label(label)
        + |cx|
        {
            for item in items {
                if checkbox(cx, item.label, item.value).key(item.key).changed() {
                    cx.request_rebuild();
                }
            }
        };
        changed
    }).inner
}
