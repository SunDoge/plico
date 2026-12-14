//! Timings and trigger behavior from MyGO ui/previewcard.go @ 492277acc.
//! See licenses/mygo-MIT.txt.
use super::popover_at;
use crate::{NodeId, Ui, tree::TreeInner};
use std::time::Duration;

impl TreeInner {
    pub(crate) fn preview_owner(&self, mut target: Option<NodeId>) -> Option<NodeId> {
        if self.preview_anchors.is_empty() {
            return None;
        }
        while let Some(id) = target {
            if self.preview_anchors.contains(&id) {
                return Some(id);
            }
            let pod = self.get_pod(id)?;
            if let Some(anchor) = pod.widget.as_deref().and_then(|w| w.overlay_anchor())
                && self.preview_anchors.contains(&anchor)
                && self.popup_controls.get(&anchor) == Some(&id)
            {
                return Some(anchor);
            }
            target = pod.parent;
        }
        None
    }
}

#[derive(Default)]
struct State {
    anchor: Option<NodeId>,
    open: bool,
    dismissed: bool,
    deadline: Option<Duration>,
}

/// A non-modal interactive preview attached to a previously mounted trigger.
#[must_use]
pub struct PreviewCard<'a> {
    anchor: NodeId,
    label: &'a str,
    delay: Duration,
    close_delay: Duration,
    width: f32,
}

pub fn preview_card(label: &str, anchor: NodeId) -> PreviewCard<'_> {
    PreviewCard {
        label,
        anchor,
        delay: Duration::from_millis(600),
        close_delay: Duration::from_millis(300),
        width: 320.,
    }
}

impl PreviewCard<'_> {
    pub fn delay(mut self, value: Duration) -> Self {
        self.delay = value;
        self
    }
    pub fn close_delay(mut self, value: Duration) -> Self {
        self.close_delay = value;
        self
    }
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        let anchor = self.anchor;
        ui.tree.get_pod(anchor)?;
        ui.tree.preview_anchors.insert(anchor);
        let active = ui.tree.preview_owner(ui.tree.hovered) == Some(anchor)
            || (ui.tree.window_focused
                && ui.tree.focus_visible
                && ui.tree.preview_owner(ui.tree.focused) == Some(anchor));
        ui.local(State::default, |state, ui| {
            if state.anchor != Some(anchor) {
                *state = State {
                    anchor: Some(anchor),
                    ..State::default()
                };
            }
            if !active {
                state.dismissed = false;
            }
            let want = active && !state.dismissed;
            if want == state.open {
                state.deadline = None;
            } else {
                let now = ui.now();
                let delay = if want { self.delay } else { self.close_delay };
                let at = *state
                    .deadline
                    .get_or_insert_with(|| now.saturating_add(delay));
                if now < at {
                    ui.request_rebuild_at(at);
                } else {
                    state.deadline = None;
                    state.open = want;
                }
            }
            let was_open = state.open;
            let result = popover_at(self.label, anchor, &mut state.open)
                .width(self.width)
                .gap(8.)
                .show(ui, body);
            if was_open && !state.open {
                state.dismissed = active;
                state.deadline = None;
            }
            result
        })
    }
}
