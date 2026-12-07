//! Transient notifications following MyGO ui/toast.go at 74c3f26d (MIT).
use crate::Color;
use std::time::Duration;
mod viewport;
pub use viewport::{ToastEvent, ToastTiming, toast_viewport, toast_viewport_base};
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
            description: None,
            kind: ToastKind::default(),
            timeout_ms: 0,
            action: None,
            on_action: None,
            on_close: None,
        }
    }
    /// Show until closed.
    pub fn sticky(mut self) -> Self {
        self.timeout_ms = -1;
        self
    }
    /// Attach an action button running `on_action`, closing the toast.
    pub fn with_action(mut self, label: &str, on_action: impl FnOnce() + 'static) -> Self {
        self.action = Some(label.to_owned());
        self.on_action = Some(Box::new(on_action));
        self
    }
    pub fn with_close(mut self, on_close: impl FnOnce() + 'static) -> Self {
        self.on_close = Some(Box::new(on_close));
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
struct ToastEntry {
    toast: Toast,
    /// Show time accumulated so far; the pause skips advancing it.
    shown: Duration,
    counted_at: Option<Duration>,
    key: u64,
    motion: Option<ToastMotion>,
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
    motion_duration: Duration,
}
impl Default for ToastHost {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            announcements: Vec::new(),
            exiting: Vec::new(),
            last_tick: None,
            held: false,
            next_key: 0,
            motion_duration: Duration::from_millis(180),
        }
    }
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
        if toast.id.is_empty() {
            loop {
                toast.id = format!("toast-{}", self.next_key);
                if !self
                    .entries
                    .iter()
                    .chain(&self.exiting)
                    .any(|entry| entry.toast.id == toast.id)
                {
                    break;
                }
                self.allocate_key();
            }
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
        self.entries.push(ToastEntry {
            toast,
            shown: Duration::ZERO,
            counted_at: None,
            key,
            motion: None,
        });
    }
    /// Close the toast with `id`; an empty `id` closes every toast
    /// (MyGO CloseToast).
    pub fn close(&mut self, id: &str) {
        self.close_at(id, None);
    }
    fn close_at(&mut self, id: &str, start: Option<Duration>) {
        let now = start.or(self.last_tick).unwrap_or_default();
        let mut index = 0;
        while index < self.entries.len() {
            if !id.is_empty() && self.entries[index].toast.id != id {
                index += 1;
                continue;
            }
            let mut entry = self.entries.remove(index);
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
    /// The number of active toasts, excluding retained exit animations.
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    /// Whether there are no active toasts; exit animations may still be mounted.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Snapshot of one visible or exiting toast for retained-tree viewports.
    pub fn step_frame(
        &mut self,
        now: Duration,
        interaction_ms: u16,
    ) -> (Vec<ToastFrame>, Vec<String>) {
        let announcements = std::mem::take(&mut self.announcements);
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
        self.exiting.retain(|entry| {
            entry
                .motion
                .as_ref()
                .is_some_and(|motion| motion.active(now))
        });
        let hidden = self.entries.len().saturating_sub(3);
        for entry in &mut self.entries[..hidden] {
            entry.motion = None;
        }
        let mut expired = Vec::new();
        for entry in &mut self.entries {
            let gap = entry
                .counted_at
                .replace(now)
                .map_or(Duration::ZERO, |before| now.saturating_sub(before));
            if !self.held {
                entry.shown = entry.shown.saturating_add(gap);
            }
            if entry.toast.life().is_some_and(|life| entry.shown >= life) {
                expired.push(entry.toast.id.clone());
            }
        }
        for id in expired {
            self.close_at(&id, Some(now));
        }
        let hidden = self.entries.len().saturating_sub(3);
        for entry in &mut self.entries[hidden..] {
            entry.motion.get_or_insert(ToastMotion {
                from: 0.,
                to: 1.,
                start: Some(now),
                duration: self.motion_duration,
            });
        }
        let mut showing: Vec<_> = self.entries[hidden..]
            .iter()
            .map(|entry| (entry, false))
            .chain(self.exiting.iter().map(|entry| (entry, true)))
            .collect();
        showing.sort_by_key(|(entry, _)| entry.key);
        let frames = showing
            .into_iter()
            .map(|(entry, exiting)| ToastFrame {
                key: entry.key,
                id: entry.toast.id.clone(),
                title: entry.toast.title.clone(),
                description: entry.toast.description.clone(),
                action: entry.toast.action.clone(),
                accent: entry.toast.kind.accent(),
                value: entry.motion.as_ref().map_or(1., |motion| motion.value(now)),
                exiting,
            })
            .collect();
        (frames, announcements)
    }

    /// Commit user interactions from the current frame and report whether motion
    /// is still active and when the next expiration deadline occurs.
    pub fn finish_frame(
        &mut self,
        now: Duration,
        held_now: bool,
        action_ids: &[String],
        close_ids: &[String],
    ) -> ToastFrameResult {
        let state_changed =
            self.held != held_now || !action_ids.is_empty() || !close_ids.is_empty();
        self.held = held_now;
        for id in action_ids {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.toast.id == *id)
                && let Some(action) = entry.toast.on_action.take()
            {
                action();
            }
            self.close_at(id, Some(now));
        }
        for id in close_ids {
            self.close_at(id, Some(now));
        }
        let next_expiry = (!self.held).then(|| {
            self.entries
                .iter()
                .filter_map(|entry| {
                    entry
                        .toast
                        .life()
                        .map(|life| now.saturating_add(life.saturating_sub(entry.shown)))
                })
                .min()
        });
        let visible = &self.entries[self.entries.len().saturating_sub(3)..];
        let animating = visible.iter().any(|entry| {
            entry
                .motion
                .as_ref()
                .is_some_and(|motion| motion.active(now))
        }) || !self.exiting.is_empty();
        ToastFrameResult {
            state_changed,
            animating,
            next_expiry: next_expiry.flatten(),
            has_visible: !self.entries.is_empty() || !self.exiting.is_empty(),
        }
    }
}

/// One toast entry rendered by a retained-tree viewport.
#[derive(Debug, Clone)]
pub struct ToastFrame {
    pub key: u64,
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub action: Option<String>,
    pub accent: Color,
    pub value: f32,
    pub exiting: bool,
}

/// Scheduling outcome from [`ToastHost::finish_frame`].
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
        struct Empty;
        impl serde::de::Visitor<'_> for Empty {
            type Value = ToastHost;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a unit")
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(ToastHost::default())
            }
        }
        deserializer.deserialize_unit(Empty)
    }
}
