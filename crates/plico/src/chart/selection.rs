// Translated from MyGO ui/chart/chart.go. See third_party/README.md.

use crate::{CollectionEvent, InnerResponse, Layout, UiContext};

use super::nearest;

/// Result of declaring a selectable drawing area.
pub struct SelectionResponse<R> {
    pub inner: R,
    pub changed: bool,
}

#[derive(Clone, Default, PartialEq)]
struct SelectionState {
    pointer_x: Option<f32>,
    last: Option<usize>,
}

const NAVIGATION: &[&str] = &["ArrowRight", "ArrowLeft", "Home", "End"];
const NAVIGATION_AND_CLEAR: &[&str] = &["ArrowRight", "ArrowLeft", "Home", "End", "Escape"];

/// Select the nearest of the ascending horizontal fractions in `xs`.
///
/// Moving the pointer horizontally selects a point. Leaving the drawing area
/// clears it. Tab focuses the area and arrows, Home, End and Escape control
/// the selection while focused, including when the mouse is stationary.
/// `describe` provides the selected value for assistive technology.
pub fn select<R>(
    area: Layout<'_, '_>,
    index: &mut Option<usize>,
    xs: &[f32],
    describe: impl FnOnce(usize) -> String,
    build: impl FnOnce(&mut UiContext<'_>, Option<usize>) -> R,
) -> InnerResponse<SelectionResponse<R>> {
    area.collection(true, false, false, false).children(|cx| {
        let old = *index;
        let local = cx.state(SelectionState::default);
        let mut state = local.get();
        *index = index.filter(|&i| i < xs.len());
        let mut keyboard_move = false;
        let mut keyboard_clear = false;
        for event in cx.engine.take_collection_events(cx.parent) {
            let CollectionEvent::Key(key) = event else {
                continue;
            };
            if xs.is_empty() || cx.inherited.disabled {
                continue;
            }
            let last = xs.len() - 1;
            let next = match key.key.as_str() {
                "ArrowRight" => index.map_or(0, |i| (i + 1).min(last)),
                "ArrowLeft" => index.map_or(last, |i| i.saturating_sub(1)),
                "Home" => 0,
                "End" => last,
                "Escape" => {
                    *index = None;
                    keyboard_clear = true;
                    continue;
                }
                _ => continue,
            };
            *index = Some(next);
            keyboard_move = true;
        }

        let normalized_x = cx.pointer_fraction().map(|p| p[0]);
        let width = cx.layout_size().map(|s| s[0]);
        let pointer = normalized_x.zip(width).filter(|_| cx.hovered_within());
        let pointer_x = pointer.map(|(fraction, width)| fraction * width);
        if let Some((fraction, _)) = pointer {
            if !keyboard_move && !keyboard_clear && pointer_x != state.pointer_x {
                *index = nearest(xs, fraction);
            }
        } else if state.pointer_x.is_some() {
            *index = None;
        }
        state.pointer_x = pointer_x;

        let shortcuts = if xs.is_empty() {
            &[][..]
        } else if index.is_some() {
            NAVIGATION_AND_CLEAR
        } else {
            NAVIGATION
        };
        cx.engine.collection_shortcuts.insert(
            cx.parent,
            crate::engine::CollectionShortcuts {
                keys: shortcuts,
                characters: crate::engine::CharacterShortcuts::None,
            },
        );
        let description = index.map(describe).filter(|value| !value.is_empty());
        if keyboard_move
            && *index != state.last
            && let Some(description) = description.as_deref()
        {
            cx.announce(description);
        }
        state.last = *index;
        cx.set_accessible_value(description);
        local.commit(state);
        SelectionResponse {
            inner: build(cx, *index),
            changed: *index != old,
        }
    })
}
