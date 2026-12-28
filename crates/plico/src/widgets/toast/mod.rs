//! Transient notifications following MyGO ui/toast.go at 74c3f26d (MIT).
use crate::Color;
use std::time::Duration;
/// The kind of toast, which tells its look: the accent stripe at its side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    /// Neutral information, the default.
    #[default]
    Info,
    /// Something succeeded.
    Success,
    /// Something failed.
    Error,
}

impl ToastKind {
    fn accent(self) -> Color {
        match self {
            Self::Info => Color::Accent,
            Self::Success => Color::Success,
            Self::Error => Color::Danger,
        }
    }
}

/// One toast in flight (MyGO Toast): a title, an optional description, a
/// lifetime and an optional action. Adding a toast with the ID of one
/// showing renews that toast.
#[derive(Default)]
pub struct Toast {
    /// Names the toast: adding one with the ID of a toast showing changes
    /// that toast, which shows anew.
    pub id: String,
    /// What the toast says, read out by assistive technology.
    pub title: String,
    /// A secondary line under the title, when present.
    pub description: Option<String>,
    /// The accent of the look.
    pub kind: ToastKind,
    /// How long the toast shows in milliseconds: 4 seconds when zero, until
    /// closed when negative. The time stops while the pointer rests on it.
    pub timeout_ms: i32,
    /// Labels the action button that runs `on_action` and closes the toast.
    pub action: Option<String>,
    /// The boxed action, run on the UI thread when its button is clicked.
    pub on_action: Option<Box<dyn FnOnce()>>,
    /// Runs once on dismissal, expiry, or after the action.
    pub on_close: Option<Box<dyn FnOnce()>>,
}

impl Toast {
    /// A plain toast with the message as its ID: one already showing renews.
    pub fn message(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            id: title.clone(),
            title,
            ..Default::default()
        }
    }
    crate::builder_setters! {
        /// Show until closed.
        sticky() => timeout_ms = -1;
        with_close(on_close: impl FnOnce() + 'static) => on_close = Some(Box::new(on_close));
    }
    /// Attach an action button running `on_action`, closing the toast.
    pub fn with_action(mut self, label: &str, on_action: impl FnOnce() + 'static) -> Self {
        self.action = Some(label.to_owned());
        self.on_action = Some(Box::new(on_action));
        self
    }

    fn life(&self) -> Option<Duration> {
        match self.timeout_ms {
            negative if negative < 0 => None,
            0 => Some(Duration::from_millis(4000)),
            ms => Some(Duration::from_millis(u64::try_from(ms).unwrap_or(4000))),
        }
    }
}

/// One showing toast with its accumulated show time.
#[derive(crate::Defaults)]
#[required(toast, key)]
struct ToastEntry {
    toast: Toast,
    /// Show time accumulated so far; the pause skips advancing it.
    shown: Duration,
    counted_at: Option<Duration>,
    key: u64,
    motion: Option<ToastMotion>,
}

impl ToastEntry {
    fn animating(&self, now: Duration) -> bool {
        self.motion
            .as_ref()
            .is_some_and(|motion| motion.active(now))
    }
}

// A small component-local presence tween, sampled only from the injected clock.
// Retargeting starts at the displayed value, so closing/reopening never jumps.
struct ToastMotion {
    from: f32,
    to: f32,
    start: Option<Duration>,
    duration: Duration,
}
impl ToastMotion {
    fn value(&self, now: Duration) -> f32 {
        let t = if self.duration.is_zero() {
            1.
        } else {
            (now.saturating_sub(self.start.unwrap_or(now)).as_secs_f32()
                / self.duration.as_secs_f32())
            .min(1.)
        };
        self.from + (self.to - self.from) * (1. - (1. - t).powi(3))
    }
    fn active(&self, now: Duration) -> bool {
        self.from != self.to
            && !self.duration.is_zero()
            && self
                .start
                .is_none_or(|start| now.saturating_sub(start) < self.duration)
    }
}

/// The toast host's state: the toasts in flight, oldest first. Own it near
/// the application root; it is host-local by construction (the action is a
/// boxed callback and the countdown runs on the frame clock) and never
/// enters checkpoints.
#[derive(plico::Defaults)]
pub struct ToastHost {
    entries: Vec<ToastEntry>,
    announcements: Vec<String>,
    /// Frame time of the last viewport pass; the gap advances the countdown.
    last_tick: Option<Duration>,
    /// Whether the pointer rested on the toasts last frame (MyGO pauses
    /// while hovered): the current pass holds the time still meanwhile.
    held: bool,
    exiting: Vec<ToastEntry>,
    next_key: u64,
    #[initial(Duration::from_millis(180))]
    motion_duration: Duration,
}

impl ToastHost {
    /// Show `toast` near the bottom of the window: a toast with the ID of
    /// one showing renews it; new ones stack under the newest, three show
    /// at most, older ones waiting hidden (MyGO toastLimit).
    pub fn add(&mut self, mut toast: Toast) {
        self.assign_id(&mut toast);
        self.insert(toast);
    }

    fn assign_id(&mut self, toast: &mut Toast) {
        if !toast.id.is_empty() {
            return;
        }
        loop {
            toast.id = format!("toast-{}", self.next_key);
            if self
                .entries
                .iter()
                .chain(&self.exiting)
                .all(|entry| entry.toast.id != toast.id)
            {
                return;
            }
            self.allocate_key();
        }
    }

    /// Show a toast and obtain its ID for later dismissal. Empty IDs are generated.
    pub fn add_with_id(&mut self, mut toast: Toast) -> String {
        self.assign_id(&mut toast);
        let id = toast.id.clone();
        self.insert(toast);
        id
    }

    fn allocate_key(&mut self) -> u64 {
        let key = self.next_key;
        self.next_key = key.checked_add(1).expect("toast identity exhausted");
        key
    }

    fn insert(&mut self, toast: Toast) {
        self.announcements.push(toast.title.clone());
        self.announcements.extend(toast.description.iter().cloned());
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.toast.id == toast.id)
        {
            entry.toast = toast;
            entry.shown = Duration::ZERO;
            entry.counted_at = None;
            return;
        }
        if let Some(index) = self
            .exiting
            .iter()
            .position(|entry| entry.toast.id == toast.id)
        {
            let mut entry = self.exiting.remove(index);
            let now = self.last_tick.unwrap_or_default();
            let from = entry.motion.as_ref().map_or(0., |motion| motion.value(now));
            entry.motion = Some(ToastMotion {
                from,
                to: 1.,
                start: None,
                duration: self.motion_duration,
            });
            entry.toast = toast;
            entry.shown = Duration::ZERO;
            entry.counted_at = None;
            self.entries.push(entry);
            return;
        }
        let key = self.allocate_key();
        self.entries.push(ToastEntry::with_defaults(toast, key));
    }
    /// Close the toast with `id`; an empty `id` closes every toast
    /// (MyGO CloseToast).
    pub fn close(&mut self, id: &str) {
        self.retire(None, |entry| id.is_empty() || entry.toast.id == id);
    }
    fn retire(&mut self, start: Option<Duration>, close: impl FnMut(&mut ToastEntry) -> bool) {
        let now = start.or(self.last_tick).unwrap_or_default();
        for mut entry in self.entries.extract_if(.., close) {
            if let Some(close) = entry.toast.on_close.take() {
                close();
            }
            // A queued toast that has never appeared has no pixels to retire.
            if let Some(motion) = &entry.motion {
                let from = motion.value(now);
                entry.motion = Some(ToastMotion {
                    from,
                    to: 0.,
                    start,
                    duration: self.motion_duration,
                });
                entry.toast.on_action = None;
                self.exiting.push(entry);
            }
        }
    }
    crate::field_getters! {
        (&self);
        /// The number of active toasts, excluding retained exit animations.
        len: usize => self.entries.len(),
        /// Whether there are no active toasts; exit animations may still be mounted.
        is_empty: bool => self.entries.is_empty(),
    }

    /// Render borrowed toast content, then commit interactions and determine the
    /// next wake-up. Only the renderer for this frame can set the interaction flags.
    pub fn with_frame(
        &mut self,
        now: Duration,
        interaction_ms: u16,
        render: impl FnOnce(&mut [ToastFrame<'_>], Vec<String>),
    ) -> ToastFrameResult {
        self.advance(now, interaction_ms);
        let announcements = std::mem::take(&mut self.announcements);
        let mut cards = self.cards(now);
        render(&mut cards, announcements);
        let held = cards.iter().any(|card| !card.exiting && card.held);
        let mut clicks: Vec<_> = cards
            .into_iter()
            .filter(|card| !card.exiting && (card.activated || card.dismissed))
            .map(|card| (card.key, card.activated))
            .collect();
        // Preserve action-before-dismiss ordering when several events arrive.
        clicks.sort_by_key(|&(_, activate)| !activate);
        self.finish_frame(now, held, clicks)
    }

    fn advance(&mut self, now: Duration, interaction_ms: u16) {
        self.last_tick = Some(now);
        self.motion_duration = Duration::from_millis(u64::from(interaction_ms));
        for entry in self.entries.iter_mut().chain(&mut self.exiting) {
            if let Some(motion) = &mut entry.motion {
                motion.start.get_or_insert(now);
                if self.motion_duration.is_zero() {
                    motion.duration = Duration::ZERO;
                }
            }
        }
        self.exiting.retain(|entry| entry.animating(now));
        let hidden = self.hidden();
        for entry in &mut self.entries[..hidden] {
            entry.motion = None;
        }
        let held = self.held;
        self.retire(Some(now), |entry| {
            let gap = entry
                .counted_at
                .replace(now)
                .map_or(Duration::ZERO, |before| now.saturating_sub(before));
            if !held {
                entry.shown = entry.shown.saturating_add(gap);
            }
            entry.toast.life().is_some_and(|life| entry.shown >= life)
        });
        let hidden = self.hidden();
        for entry in &mut self.entries[hidden..] {
            entry.motion.get_or_insert(ToastMotion {
                from: 0.,
                to: 1.,
                start: Some(now),
                duration: self.motion_duration,
            });
        }
    }

    fn hidden(&self) -> usize {
        self.entries.len().saturating_sub(3)
    }

    fn visible(&self) -> &[ToastEntry] {
        &self.entries[self.hidden()..]
    }

    fn cards(&self, now: Duration) -> Vec<ToastFrame<'_>> {
        let mut frames: Vec<_> = self
            .visible()
            .iter()
            .map(|entry| (entry, false))
            .chain(self.exiting.iter().map(|entry| (entry, true)))
            .map(|(entry, exiting)| ToastFrame {
                key: entry.key,
                title: &entry.toast.title,
                description: entry.toast.description.as_deref(),
                action: entry.toast.action.as_deref(),
                held: false,
                activated: false,
                dismissed: false,
                accent: entry.toast.kind.accent(),
                value: entry.motion.as_ref().map_or(1., |motion| motion.value(now)),
                exiting,
            })
            .collect();
        frames.sort_unstable_by_key(|frame| frame.key);
        frames
    }

    /// Commit user interactions from the current frame and report whether motion
    /// is still active and when the next expiration deadline occurs.
    fn finish_frame(
        &mut self,
        now: Duration,
        held_now: bool,
        clicks: Vec<(u64, bool)>,
    ) -> ToastFrameResult {
        let state_changed = self.held != held_now || !clicks.is_empty();
        self.held = held_now;
        for (key, activate) in clicks {
            self.retire(Some(now), |entry| {
                if entry.key != key {
                    return false;
                }
                if activate && let Some(action) = entry.toast.on_action.take() {
                    action();
                }
                true
            });
        }
        let next_expiry = if self.held {
            None
        } else {
            self.entries
                .iter()
                .filter_map(|entry| {
                    let remaining = entry.toast.life()?.saturating_sub(entry.shown);
                    Some(now.saturating_add(remaining))
                })
                .min()
        };
        let animating =
            !self.exiting.is_empty() || self.visible().iter().any(|entry| entry.animating(now));
        ToastFrameResult {
            state_changed,
            animating,
            next_expiry,
            has_visible: !self.entries.is_empty() || !self.exiting.is_empty(),
        }
    }
}

/// One toast entry rendered by a retained-tree viewport.
#[derive(Debug)]
pub struct ToastFrame<'a> {
    key: u64,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub action: Option<&'a str>,
    /// Hold the countdown while hovered or keyboard-focused.
    pub held: bool,
    /// Invoke the action once and close the toast.
    pub activated: bool,
    /// Close without invoking the action.
    pub dismissed: bool,
    pub accent: Color,
    pub value: f32,
    pub exiting: bool,
}

impl ToastFrame<'_> {
    pub fn key(&self) -> u64 {
        self.key
    }
}

/// Scheduling outcome from [`ToastHost::with_frame`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ToastFrameResult {
    pub state_changed: bool,
    pub animating: bool,
    pub next_expiry: Option<Duration>,
    pub has_visible: bool,
}

// Toasts are transient runtime state, like hover and press: clones of the
// application state and restored checkpoints carry none of them, so every
// snapshot-related trait encodes an empty host.
impl Clone for ToastHost {
    fn clone(&self) -> Self {
        Self::default()
    }
}
impl std::fmt::Debug for ToastHost {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_list()
            .entries(self.entries.iter().map(|e| &e.toast.title))
            .finish()
    }
}
impl PartialEq for ToastHost {
    fn eq(&self, other: &Self) -> bool {
        self.entries
            .iter()
            .map(|e| e.toast.id.as_str())
            .eq(other.entries.iter().map(|e| e.toast.id.as_str()))
    }
}
impl serde::Serialize for ToastHost {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_unit()
    }
}
impl<'de> serde::Deserialize<'de> for ToastHost {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        <() as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self::default())
    }
}

#[test]
fn viewport_holds_then_activates_before_closing_once() {
    use std::{cell::Cell, rc::Rc};
    let step = Rc::new(Cell::new(0));
    let action = step.clone();
    let close = step.clone();
    let mut host = ToastHost::default();
    host.add(
        Toast::message("Saved")
            .with_action("Undo", move || {
                assert_eq!(action.replace(1), 0);
            })
            .with_close(move || assert_eq!(close.replace(2), 1)),
    );
    let first = host.with_frame(Duration::ZERO, 180, |cards, log| {
        assert_eq!(log, ["Saved"]);
        cards[0].held = true;
    });
    assert!(first.animating && first.next_expiry.is_none());
    let clicked = host.with_frame(Duration::from_secs(5), 180, |cards, log| {
        assert!(log.is_empty());
        assert_eq!(cards[0].action, Some("Undo"));
        cards[0].activated = true;
        cards[0].dismissed = true;
    });
    assert_eq!(step.get(), 2);
    assert!(host.is_empty() && clicked.animating);
    let end = host.with_frame(Duration::from_secs(6), 180, |cards, _| {
        assert!(cards.is_empty())
    });
    assert!(!end.has_visible && !end.animating);
}
