//! Pure winit to Plico event translation helpers.
//!
//! Everything in this module is a side-effect-free mapping from winit types
//! (`TouchPhase`, `PointerSource`, `Key`, `ModifiersState`, …) to the
//! host-agnostic [`plico_renderer::source`] vocabulary, plus the frame-wake and
//! custom-decoration geometry decisions that depend only on their arguments.
//! Keeping them free of `App` state makes them directly unit-testable.

use std::time::{Duration, Instant};

use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{
    ButtonSource, DeviceId, FingerId, Force, MouseButton, TabletToolData,
    TabletToolKind as WinitTabletToolKind, TouchPhase,
};
use winit::event::{PointerKind as WinitPointerKind, PointerSource};
use winit::event_loop::ControlFlow;
use winit::keyboard::{Key, KeyLocation as WinitKeyLocation, ModifiersState, PhysicalKey};
use winit::raw_window_handle::RawWindowHandle;
use winit::window::{ImeHint, ImePurpose as WinitImePurpose, ResizeDirection};

use plico_renderer::platform::window_lifecycle::WindowCapabilities;
use plico_renderer::source::{
    EventResponse, GesturePhase, KeyLocation, Modifiers, Point, PointerButton, PointerId,
    PointerProperties, PointerType, TabletToolKind,
};

pub(super) fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

pub(super) const fn gesture_phase(phase: TouchPhase) -> GesturePhase {
    match phase {
        TouchPhase::Started => GesturePhase::Started,
        TouchPhase::Moved => GesturePhase::Changed,
        TouchPhase::Ended => GesturePhase::Ended,
        TouchPhase::Cancelled => GesturePhase::Cancelled,
    }
}

pub(super) use plico_renderer::platform::allowed_external_url;

pub(super) fn update_present_retry(presented: bool, retry_pending: &mut bool) -> bool {
    if presented {
        *retry_pending = false;
        false
    } else if !*retry_pending {
        *retry_pending = true;
        true
    } else {
        false
    }
}

pub(super) fn window_capabilities(handle: Option<RawWindowHandle>) -> WindowCapabilities {
    WindowCapabilities {
        mutable_visibility: !matches!(handle, Some(RawWindowHandle::Wayland(_))),
    }
}

// Undecorated windows have no compositor-drawn border to grab. Keep this in
// logical pixels so the target remains usable at every display scale; the
// outer few pixels are otherwise surprisingly difficult to hit on touchpads.
pub(super) const CUSTOM_DECORATION_RESIZE_BORDER: f64 = 12.0;

pub(super) fn content_pointer_position(
    position: PhysicalPosition<f64>,
    scale: f64,
    offset: [f64; 2],
) -> Point {
    Point {
        x: position.x / scale - offset[0],
        y: position.y / scale - offset[1],
    }
}

pub(super) fn resize_direction_at(
    position: Point,
    width: f64,
    height: f64,
    border: f64,
    edges: plico_renderer::WindowResizeEdges,
) -> Option<ResizeDirection> {
    if width <= 0.0
        || height <= 0.0
        || position.x < 0.0
        || position.y < 0.0
        || position.x > width
        || position.y > height
    {
        return None;
    }
    let border = border.max(0.0).min(width * 0.5).min(height * 0.5);
    let west = edges.contains(plico_renderer::WindowResizeEdges::LEFT) && position.x <= border;
    let east =
        edges.contains(plico_renderer::WindowResizeEdges::RIGHT) && position.x >= width - border;
    let north = edges.contains(plico_renderer::WindowResizeEdges::TOP) && position.y <= border;
    let south =
        edges.contains(plico_renderer::WindowResizeEdges::BOTTOM) && position.y >= height - border;
    match (west, east, north, south) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, _, _, _) => Some(ResizeDirection::West),
        (_, true, _, _) => Some(ResizeDirection::East),
        (_, _, true, _) => Some(ResizeDirection::North),
        (_, _, _, true) => Some(ResizeDirection::South),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameWake {
    Idle,
    Redraw,
    Deadline(Instant),
}

/// One extra animation frame while waiting for a slow Wayland callback.
/// Without it a frame just over one refresh takes two full refreshes:
/// the CPU cannot start work until the previous GPU buffer is displayed.
#[cfg(target_os = "linux")]
#[derive(Default)]
pub(super) struct WaylandLead {
    deadline: Option<Instant>,
    period: Option<Duration>,
    late: bool,
    pub(super) pipelined: bool,
}

#[cfg(target_os = "linux")]
impl WaylandLead {
    pub(super) fn arm(
        &mut self,
        start: Instant,
        submitted: Instant,
        hz: Option<f64>,
        sample: Option<(Instant, Duration)>,
    ) {
        self.deadline = None;
        let fallback = hz
            .filter(|hz| hz.is_finite() && *hz > 0.)
            .map(|hz| Duration::from_secs_f64(1. / hz));
        let Some(period) = sample
            .map(|(_, period)| period)
            .filter(|p| !p.is_zero())
            .or(fallback)
        else {
            return;
        };
        if self.period != Some(period) {
            self.late = false;
            self.pipelined = false;
            self.period = Some(period);
        }
        let cost = submitted.saturating_duration_since(start);
        if cost >= period {
            return;
        }
        // A solitary late callback may simply be the first input after idle.
        // Count misses only in a running sequence if we have presentation data.
        let phase = sample
            .map(|(at, _)| at)
            .filter(|at| *at <= start && start - *at < period);
        if sample.is_some() && phase.is_none() && !self.pipelined {
            return;
        }
        // Leave half the measured CPU work for callback jitter. Starting
        // before the next refresh risks submitting twice for a single scan.
        let next = phase.unwrap_or(start) + period;
        let slack = cost.min(period - cost) / 2;
        self.deadline = Some((next + slack).max(start + period));
    }

    pub(super) fn callback(&mut self) {
        if self.deadline.take().is_some() {
            self.late = false;
        }
    }

    pub(super) fn cancel(&mut self) {
        self.late = false;
        self.deadline = None;
    }

    pub(super) fn poll(&mut self, now: Instant, continuous: bool) -> FrameWake {
        if !continuous {
            self.cancel();
        }
        match self.deadline {
            None => FrameWake::Idle,
            Some(deadline) if now < deadline => FrameWake::Deadline(deadline),
            Some(_) => {
                self.deadline = None;
                // Require two consecutive misses before enabling the extra
                // frame of lead until the output cadence changes.
                if self.pipelined {
                    return FrameWake::Redraw;
                }
                self.pipelined = self.late;
                self.late = true;
                // Start prefetching on the next regular callback.
                FrameWake::Idle
            }
        }
    }
}

pub(super) struct WindowWake {
    pub(super) frame: FrameWake,
    pub(super) maintenance: Option<Instant>,
}

/// Collect wake deadlines across the event loop. Like MyGO's Metal trim timer
/// (79450a1d), GPU cleanup tolerates up to 10% of the two-second idle period.
/// Use that allowance only when an already scheduled wake can do both jobs.
#[derive(Default)]
pub(super) struct WakeSchedule {
    strict: Option<Instant>,
    maintenance: [Option<Instant>; 2],
}

impl WakeSchedule {
    const TRIM_SLACK: Duration = Duration::from_millis(200);

    pub(super) fn require(&mut self, deadline: Option<Instant>) {
        if let Some(deadline) = deadline {
            self.strict = Some(self.strict.map_or(deadline, |old| old.min(deadline)));
        }
    }

    pub(super) fn add(&mut self, wake: WindowWake) {
        if let FrameWake::Deadline(deadline) = wake.frame {
            self.require(Some(deadline));
        }
        let Some(deadline) = wake.maintenance else {
            return;
        };
        match self.maintenance {
            [Some(first), next] if first < deadline => {
                self.maintenance[1] = Some(next.map_or(deadline, |old| old.min(deadline)));
            }
            [Some(first), _] if first == deadline => {}
            [first, _] => self.maintenance = [Some(deadline), first],
        }
    }

    pub(super) fn control_flow(&self) -> ControlFlow {
        self.deadline()
            .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        let [Some(first), next] = self.maintenance else {
            return self.strict;
        };
        let in_slack = |at: &Instant| at.saturating_duration_since(first) <= Self::TRIM_SLACK;
        // Earlier UI wakes stay exact. Prefer an existing UI wake within the
        // allowed interval, then another cleanup, and otherwise wake at first.
        self.strict
            .filter(in_slack)
            .or_else(|| next.filter(in_slack))
            .or(Some(first))
    }
}

pub(super) fn frame_wake(
    has_animation: bool,
    deadline: Option<Instant>,
    now: Instant,
) -> FrameWake {
    if has_animation || deadline.is_some_and(|deadline| deadline <= now) {
        FrameWake::Redraw
    } else {
        deadline.map_or(FrameWake::Idle, FrameWake::Deadline)
    }
}

/// Deadline fallback pauses continuous redraw without losing source timers.
pub(super) fn presentation_work(
    source_animation: bool,
    source_deadline: Option<Instant>,
    fallback: Option<Instant>,
) -> (bool, Option<Instant>) {
    let continuous = source_animation && fallback.is_none();
    let deadline = if continuous {
        None
    } else {
        [source_deadline, fallback].into_iter().flatten().min()
    };
    (continuous, deadline)
}
/// Display waits add one tick request; they do not throttle independent timers.
pub(super) fn display_wait_wake(
    wake: FrameWake,
    animation: bool,
    waiting: bool,
    tick_ready: bool,
) -> FrameWake {
    if waiting && tick_ready {
        FrameWake::Redraw
    } else if animation && wake == FrameWake::Redraw && !tick_ready {
        FrameWake::Idle
    } else {
        wake
    }
}

pub(super) fn scheduled_frame_wake(
    visible: bool,
    has_animation: bool,
    animation_not_before: Option<Instant>,
    reported_deadline: Option<Instant>,
    scheduled_deadline: &mut Option<Instant>,
    now: Instant,
    surface_pending: bool,
) -> FrameWake {
    // MyGO's macOS surface pauses display-link work while out of sight.
    // UI time still advances; showing the window asks for a fresh frame.
    if !visible {
        *scheduled_deadline = None;
        return FrameWake::Idle;
    }
    if has_animation {
        // MyGO's presenter resumes paced work via its drawable-ready wake.
        // Input, geometry and async invalidations can still redraw immediately;
        // only the self-sustaining animation loop waits here.
        if surface_pending {
            *scheduled_deadline = None;
            return FrameWake::Idle;
        }
        if let Some(deadline) = animation_not_before.filter(|deadline| *deadline > now) {
            *scheduled_deadline = Some(deadline);
            return FrameWake::Deadline(deadline);
        }
        *scheduled_deadline = None;
        return FrameWake::Redraw;
    }
    let Some(reported_deadline) = reported_deadline else {
        *scheduled_deadline = None;
        return FrameWake::Idle;
    };
    let deadline = scheduled_deadline
        .map(|scheduled| scheduled.min(reported_deadline))
        .unwrap_or(reported_deadline);
    let wake = frame_wake(false, Some(deadline), now);
    if wake == FrameWake::Redraw {
        *scheduled_deadline = None;
    } else {
        *scheduled_deadline = Some(deadline);
    }
    wake
}

pub(super) fn pointer_button(button: &ButtonSource) -> PointerButton {
    match button {
        ButtonSource::Mouse(MouseButton::Left) => PointerButton::Primary,
        ButtonSource::Mouse(MouseButton::Middle) => PointerButton::Auxiliary,
        ButtonSource::Mouse(MouseButton::Right) => PointerButton::Secondary,
        ButtonSource::Mouse(button) => PointerButton::Other(*button as u16),
        _ => PointerButton::Primary,
    }
}

/// Mouse history buttons are navigation keys, matching native browser and
/// MyGO routing semantics. Keeping them out of the pointer button mask avoids
/// leaving a captured pointer behind when navigation replaces the page.
pub(super) fn pointer_navigation_key(button: &ButtonSource) -> Option<&'static str> {
    match button {
        ButtonSource::Mouse(MouseButton::Back) => Some("BrowserBack"),
        ButtonSource::Mouse(MouseButton::Forward) => Some("BrowserForward"),
        _ => None,
    }
}

pub(super) fn button_mask(button: PointerButton) -> u32 {
    button.mask()
}

pub(super) fn namespaced_pointer_id(namespace: u32, raw: u64) -> PointerId {
    PointerId {
        lo: raw as u32,
        hi: ((raw >> 32) as u32) ^ namespace.rotate_left(29),
    }
}

pub(super) fn device_pointer_id(namespace: u32, device_id: Option<DeviceId>) -> PointerId {
    namespaced_pointer_id(namespace, device_id.map_or(0, |id| id.into_raw() as u64))
}

fn tablet_properties(
    device_id: Option<DeviceId>,
    primary: bool,
    kind: WinitTabletToolKind,
    data: &TabletToolData,
) -> PointerProperties {
    let angle = data.clone().angle();
    let tilt = data.clone().tilt();
    PointerProperties {
        id: device_pointer_id(2, device_id),
        pointer_type: PointerType::Pen,
        tablet_tool: tablet_tool_kind(kind),
        primary,
        pressure: data.force.as_ref().map(|force| force.normalized(angle)),
        tangential_pressure: data.tangential_force.map(f64::from),
        tilt_x: tilt.map(|tilt| f64::from(tilt.x)),
        tilt_y: tilt.map(|tilt| f64::from(tilt.y)),
        twist: data.twist.map(f64::from),
        touch_geometry: Default::default(),
    }
}

fn tablet_tool_kind(kind: WinitTabletToolKind) -> Option<TabletToolKind> {
    use WinitTabletToolKind::*;
    Some(match kind {
        Pen => TabletToolKind::Pen,
        Eraser => TabletToolKind::Eraser,
        Brush => TabletToolKind::Brush,
        Pencil => TabletToolKind::Pencil,
        Airbrush => TabletToolKind::Airbrush,
        Finger => TabletToolKind::Finger,
        Mouse => TabletToolKind::Mouse,
        Lens => TabletToolKind::Lens,
        _ => return None,
    })
}

fn touch_properties(
    finger_id: FingerId,
    primary: bool,
    force: Option<&Force>,
) -> PointerProperties {
    PointerProperties {
        pressure: force.map(|force| force.normalized(None)),
        ..pointer_kind_properties(None, primary, WinitPointerKind::Touch(finger_id))
    }
}

pub(super) fn pointer_source_properties(
    device_id: Option<DeviceId>,
    primary: bool,
    source: &PointerSource,
) -> PointerProperties {
    let kind = match source {
        PointerSource::Mouse => WinitPointerKind::Mouse,
        PointerSource::Touch { finger_id, force } => {
            return touch_properties(*finger_id, primary, force.as_ref());
        }
        PointerSource::TabletTool { data, kind } => {
            return tablet_properties(device_id, primary, *kind, data);
        }
        _ => WinitPointerKind::Unknown,
    };
    pointer_kind_properties(device_id, primary, kind)
}

pub(super) fn pointer_kind_properties(
    device_id: Option<DeviceId>,
    primary: bool,
    kind: WinitPointerKind,
) -> PointerProperties {
    let (id, pointer_type) = match kind {
        WinitPointerKind::Mouse => (namespaced_pointer_id(0, 1), PointerType::Mouse),
        WinitPointerKind::Touch(finger_id) => (
            namespaced_pointer_id(1, finger_id.into_raw() as u64),
            PointerType::Touch,
        ),
        WinitPointerKind::TabletTool(_) => (device_pointer_id(2, device_id), PointerType::Pen),
        _ => (device_pointer_id(3, device_id), PointerType::Unknown),
    };
    PointerProperties {
        id,
        pointer_type,
        primary,
        tablet_tool: match kind {
            WinitPointerKind::TabletTool(kind) => tablet_tool_kind(kind),
            _ => None,
        },
        ..PointerProperties::default()
    }
}

pub(super) fn button_source_properties(
    device_id: Option<DeviceId>,
    primary: bool,
    source: &ButtonSource,
) -> PointerProperties {
    let kind = match source {
        ButtonSource::Mouse(_) => WinitPointerKind::Mouse,
        ButtonSource::Touch { finger_id, force } => {
            return touch_properties(*finger_id, primary, force.as_ref());
        }
        ButtonSource::TabletTool { data, kind, .. } => {
            return tablet_properties(device_id, primary, *kind, data);
        }
        _ => WinitPointerKind::Unknown,
    };
    pointer_kind_properties(device_id, primary, kind)
}

pub(super) fn modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::SHIFT, state.shift_key());
    modifiers.set(Modifiers::CONTROL, state.control_key());
    modifiers.set(Modifiers::ALT, state.alt_key());
    modifiers.set(Modifiers::META, state.meta_key());
    modifiers
}

pub(super) fn logical_key_name(key: &Key) -> String {
    match key {
        Key::Named(named) => format!("{named:?}"),
        other => other
            .to_text()
            .map_or_else(|| format!("{other:?}"), str::to_owned),
    }
}

/// DOM-compatible physical key identity shared by native and browser hosts.
/// Formatting `PhysicalKey` itself would produce `Code(KeyK)`, while the web
/// host and the public `Shortcut::physical("KeyK", ..)` API use `KeyK`.
pub(super) fn physical_key_name(key: PhysicalKey) -> String {
    match key {
        PhysicalKey::Code(code) => format!("{code:?}"),
        PhysicalKey::Unidentified(code) => format!("Unidentified({code:?})"),
    }
}

pub(super) fn key_location(location: WinitKeyLocation) -> KeyLocation {
    match location {
        WinitKeyLocation::Standard => KeyLocation::Standard,
        WinitKeyLocation::Left => KeyLocation::Left,
        WinitKeyLocation::Right => KeyLocation::Right,
        WinitKeyLocation::Numpad => KeyLocation::Numpad,
    }
}

pub(super) fn printable_key_text(text: &str) -> Option<String> {
    let text: String = text
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    (!text.is_empty()).then_some(text)
}

pub(super) fn committed_key_text(
    text: Option<&str>,
    text_with_all_modifiers: Option<&str>,
    modifiers: Modifiers,
    ime_composing: bool,
) -> Option<String> {
    // Windows and Linux can continue reporting physical keyboard events
    // while an IME owns the text stream. Only Ime::Commit may insert text
    // until preedit ends, otherwise phonetic input can be inserted twice.
    if ime_composing {
        return None;
    }
    if modifiers.control() && modifiers.alt() && !modifiers.meta() {
        text_with_all_modifiers.and_then(printable_key_text)
    } else if !modifiers.control() && !modifiers.meta() {
        text.and_then(printable_key_text)
    } else {
        None
    }
}

pub(super) fn unconsumed_key_text(
    text: Option<String>,
    response: &EventResponse,
) -> Option<String> {
    text.filter(|_| !response.consume_key_text)
}

pub(super) fn ime_cursor_rect(area: Option<[f64; 4]>) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let [x0, y0, x1, y1] = area.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    (
        LogicalPosition::new(x0, y0),
        LogicalSize::new((x1 - x0).max(1.0), (y1 - y0).max(1.0)),
    )
}

pub(super) fn ime_hint_and_purpose(state: Option<&crate::ImeState>) -> (ImeHint, WinitImePurpose) {
    let Some(state) = state else {
        return (ImeHint::NONE, WinitImePurpose::Normal);
    };
    let mut hint = ImeHint::NONE;
    if state.multiline {
        hint |= ImeHint::MULTILINE;
    }
    if state.completion {
        hint |= ImeHint::COMPLETION;
    }
    if state.spellcheck {
        hint |= ImeHint::SPELLCHECK;
    }
    let purpose = match state.purpose {
        plico_renderer::WidgetImePurpose::OneTimeCode { numeric: false }
        | plico_renderer::WidgetImePurpose::Normal => WinitImePurpose::Normal,
        plico_renderer::WidgetImePurpose::OneTimeCode { numeric: true } => WinitImePurpose::Number,
        plico_renderer::WidgetImePurpose::Password => WinitImePurpose::Password,
        plico_renderer::WidgetImePurpose::Terminal => WinitImePurpose::Terminal,
        plico_renderer::WidgetImePurpose::Number => WinitImePurpose::Number,
        plico_renderer::WidgetImePurpose::Phone => WinitImePurpose::Phone,
        plico_renderer::WidgetImePurpose::Url => WinitImePurpose::Url,
        plico_renderer::WidgetImePurpose::Email => WinitImePurpose::Email,
        plico_renderer::WidgetImePurpose::Pin => WinitImePurpose::Pin,
        plico_renderer::WidgetImePurpose::Date => WinitImePurpose::Date,
        plico_renderer::WidgetImePurpose::Time => WinitImePurpose::Time,
        plico_renderer::WidgetImePurpose::DateTime => WinitImePurpose::DateTime,
    };
    (hint, purpose)
}

pub(super) fn ime_client_changed(
    previous: Option<&crate::ImeState>,
    next: Option<&crate::ImeState>,
) -> bool {
    matches!((previous, next), (Some(previous), Some(next)) if previous.client_id != next.client_id)
}

#[cfg(test)]
mod transaction_wake_tests {
    use super::*;
    #[test]
    fn static_resize_requests_a_display_tick_and_stops_after_submission() {
        assert_eq!(presentation_work(false, None, None), (false, None));
        assert_eq!(
            display_wait_wake(FrameWake::Idle, false, true, false),
            FrameWake::Idle
        );
        assert_eq!(
            display_wait_wake(FrameWake::Idle, false, true, true),
            FrameWake::Redraw
        );
        let now = Instant::now();
        assert_eq!(
            display_wait_wake(FrameWake::Deadline(now), false, true, false),
            FrameWake::Deadline(now)
        );
        assert_eq!(
            display_wait_wake(FrameWake::Redraw, false, true, false),
            FrameWake::Redraw,
            "independent source deadline remains immediate"
        );
    }
    #[test]
    fn fallback_wait_retains_deadlines_and_suspends_continuous_polling() {
        let now = Instant::now();
        let fallback = now + Duration::from_millis(16);
        assert_eq!(
            presentation_work(true, None, Some(fallback)),
            (false, Some(fallback))
        );
        let earlier = now + Duration::from_millis(4);
        assert_eq!(
            presentation_work(false, Some(earlier), Some(fallback)),
            (false, Some(earlier))
        );
        let mut scheduled = None;
        assert_eq!(
            scheduled_frame_wake(
                true,
                false,
                None,
                Some(fallback),
                &mut scheduled,
                now,
                false
            ),
            FrameWake::Deadline(fallback)
        );
        assert_eq!(
            scheduled_frame_wake(
                true,
                false,
                None,
                Some(fallback),
                &mut scheduled,
                fallback,
                false
            ),
            FrameWake::Redraw
        );
    }
}
