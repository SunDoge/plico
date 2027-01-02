//! Backend-neutral window, input, host-action, and frame diagnostic contracts.

use std::{path::PathBuf, sync::Arc};

pub use crate::platform::accessibility::{
    SemanticAction, SemanticCurrent, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticSortDirection, SemanticStates, SemanticToggleState,
};

/// Logical pixel delta emitted for one discrete mouse-wheel line.
///
/// Consumers with line-based scrolling should accumulate pixel deltas against
/// this value so high-resolution trackpads and discrete wheels share one unit.
pub const WHEEL_LINE_DELTA: f64 = 40.0;
/// Host multi-click policy in logical window coordinates. Time is compared
/// against the UI's injected clock; this value never reads a system clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiClickSettings {
    /// Maximum time between successive presses.
    pub interval: std::time::Duration,
    /// Maximum radial movement between presses, in logical pixels.
    pub distance: f64,
}
impl Default for MultiClickSettings {
    fn default() -> Self {
        Self {
            interval: std::time::Duration::from_millis(500),
            distance: 4.,
        }
    }
}
impl MultiClickSettings {
    /// Replace invalid spatial thresholds with the portable default.
    pub fn normalized(self) -> Self {
        if self.distance.is_finite() && self.distance >= 0. {
            self
        } else {
            Self {
                distance: Self::default().distance,
                ..self
            }
        }
    }
    /// Check time and distance; callers retain button, pointer and target checks.
    pub fn accepts(self, previous: Point, current: Point, elapsed: std::time::Duration) -> bool {
        let settings = self.normalized();
        elapsed <= settings.interval
            && (current.x - previous.x).hypot(current.y - previous.y) <= settings.distance
    }
}

#[derive(Debug, Clone, Copy, PartialEq, plico::Defaults)]
/// Current native window state delivered to a frame source.
pub struct WindowMetrics {
    /// Stable Wabou window identifier, independent of platform handles.
    #[initial(crate::platform::initial_window_resource_key(0))]
    pub window_key: crate::platform::WindowResourceKey,
    /// Logical client-area width.
    pub logical_width: u32,
    /// Logical client-area height.
    pub logical_height: u32,
    /// Physical surface width.
    pub physical_width: u32,
    /// Physical surface height.
    pub physical_height: u32,
    /// Physical pixels per logical pixel.
    #[initial(1.0)]
    pub scale_factor: f64,
    /// System bars, cutouts and keyboard coverage in logical window coordinates.
    pub safe_area: plico::Edges<f32>,
    /// Whether the native window is maximized.
    pub maximized: bool,
    /// Whether the native window is fullscreen.
    pub fullscreen: bool,
    /// Native caption buttons overlay application content and need its header height.
    pub titlebar_overlay: bool,
    /// Edges adjacent to another part of the compositor's tiling layout.
    #[initial(crate::platform::WindowResizeEdges::empty())]
    pub tiled_edges: crate::platform::WindowResizeEdges,
    /// Whether the native window owns keyboard focus.
    pub focused: bool,
    /// Outer-window horizontal desktop coordinate, when the platform exposes it.
    pub outer_x: Option<i32>,
    /// Outer-window vertical desktop coordinate, when the platform exposes it.
    pub outer_y: Option<i32>,
    /// Whether the compositor reports the window as completely hidden.
    pub occluded: bool,
    /// Current native light/dark preference, when reported by the platform.
    #[initial(Some(ColorScheme::Light))]
    pub color_scheme: Option<ColorScheme>,
    /// Whether the platform requests reduced non-essential motion.
    pub reduced_motion: bool,
    /// Whether native materials should use an opaque fallback.
    pub reduced_transparency: bool,
    /// Whether semantic borders and secondary text should have more contrast.
    pub high_contrast: bool,
}
impl WindowMetrics {
    /// Change the motion preference while keeping the window geometry and other preferences.
    pub fn with_reduced_motion(mut self, enabled: bool) -> Self {
        self.reduced_motion = enabled;
        self
    }

    /// Convert physical edge occlusion (top, right, bottom, left) to logical pixels.
    pub fn with_physical_safe_area(mut self, insets: [u32; 4]) -> Self {
        let [top, right, bottom, left] = insets.map(|v| (f64::from(v) / self.scale_factor) as f32);
        self.safe_area = plico::Edges::new(top, right, bottom, left);
        self
    }

    /// Project native display preferences into the renderer-free UI contract.
    pub fn display_preferences(self) -> plico::DisplayPreferences {
        plico::DisplayPreferences {
            reduce_motion: self.reduced_motion,
            reduce_transparency: self.reduced_transparency,
            high_contrast: self.high_contrast,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Platform color preference associated with a native window.
pub enum ColorScheme {
    /// Prefer a light application palette.
    Light,
    /// Prefer a dark application palette.
    Dark,
}

/// Wabou's renderer-independent input model. Web-style events are an adapter
/// concern of individual frame sources, not part of the shell contract.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Horizontal logical coordinate.
    pub x: f64,
    /// Vertical logical coordinate.
    pub y: f64,
}

impl Point {
    /// A point in logical window coordinates.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Center of logical layout bounds, computed at layout precision before widening.
    pub fn center_of([left, top, right, bottom]: [f32; 4]) -> Self {
        Self {
            x: (f64::from(left) + f64::from(right)) * 0.5,
            y: (f64::from(top) + f64::from(bottom)) * 0.5,
        }
    }
}

impl From<[f32; 2]> for Point {
    fn from([x, y]: [f32; 2]) -> Self {
        Self::new(x.into(), y.into())
    }
}

impl From<kurbo::Point> for Point {
    fn from(point: kurbo::Point) -> Self {
        Self {
            x: point.x,
            y: point.y,
        }
    }
}

impl From<Point> for kurbo::Point {
    fn from(point: Point) -> Self {
        Self::new(point.x, point.y)
    }
}

pub use plico::{KeyEvent, KeyLocation, KeyPhase, Modifiers, StandardShortcut};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Pointer button independent of winit and DOM numbering.
pub enum PointerButton {
    /// Main activation button, normally left.
    Primary,
    /// Auxiliary button, normally middle.
    Auxiliary,
    /// Context-menu button, normally right.
    Secondary,
    /// Platform button not covered by the standard variants.
    Other(u16),
}

impl PointerButton {
    /// Corresponding button-state bit in desktop hosts.
    /// Extra buttons without a representable ordinal return zero.
    pub fn mask(self) -> u32 {
        match self {
            Self::Primary => 1,
            Self::Auxiliary => 2,
            Self::Secondary => 4,
            Self::Other(index) if (3..32).contains(&index) => 1 << index,
            Self::Other(_) => 0,
        }
    }

    /// Synthesize an unmodified button event. Use [`UiEvent::mouse`] to
    /// specify a chord or a button mask from an actual device.
    pub fn at(self, phase: PointerPhase, position: Point) -> UiEvent {
        UiEvent::mouse_button(phase, position, self, Modifiers::empty())
    }

    /// Update a host's held-button mask and report the matching edge.
    pub fn transition(self, buttons: &mut u32, pressed: bool) -> PointerPhase {
        if pressed {
            *buttons |= self.mask();
            PointerPhase::Down
        } else {
            *buttons &= !self.mask();
            PointerPhase::Up
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Lifecycle phase of a pointer interaction.
pub enum PointerPhase {
    /// Pointer entered the native window.
    Enter,
    /// Pointer moved without changing button state.
    Move,
    /// A button was pressed.
    Down,
    /// A button was released.
    Up,
    /// The platform cancelled the active pointer sequence.
    Cancel,
    /// Pointer left the native window.
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
/// Stable identity of one active native pointer, represented as fixed-width words.
pub struct PointerId {
    /// Low 32 bits.
    pub lo: u32,
    /// High 32 bits, including a source namespace.
    pub hi: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Native pointer category exposed without DOM compatibility aliases.
pub enum PointerType {
    /// Conventional mouse or mouse-compatible pointing device.
    Mouse,
    /// Direct touchscreen contact.
    Touch,
    /// Tablet pen, eraser, brush, or similar tool.
    Pen,
    /// Platform source which cannot be classified reliably.
    #[default]
    Unknown,
}

/// Physical tool reported by a tablet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TabletToolKind {
    /// Standard pen tip.
    Pen,
    /// Eraser tip or a dedicated eraser.
    Eraser,
    /// Brush tool.
    Brush,
    /// Pencil tool.
    Pencil,
    /// Airbrush tool, often with an adjustable slider.
    Airbrush,
    /// Finger reported by the tablet tool protocol.
    Finger,
    /// Mouse-shaped tablet tool that reports absolute coordinates.
    Mouse,
    /// Absolute tablet tool with a precision lens.
    Lens,
}

/// Native touchscreen contact ellipse, with logical diameters in source coordinates.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct TouchGeometry {
    /// Major and minor diameters in that order, when the device reports them.
    pub diameters: Option<[f32; 2]>,
    /// Clockwise major-axis angle from the positive Y-axis, in degrees.
    pub orientation: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, plico::Defaults)]
/// Device properties accompanying a pointer transition.
pub struct PointerProperties {
    /// Identity stable for the active pointer sequence.
    #[initial(PointerId { lo: 1, hi: 0 })]
    pub id: PointerId,
    /// Native pointer category.
    #[initial(PointerType::Mouse)]
    pub pointer_type: PointerType,
    /// Specific tablet tool, when the platform reports one.
    pub tablet_tool: Option<TabletToolKind>,
    /// Whether this is the primary pointer for its category.
    #[initial(true)]
    pub primary: bool,
    /// Normalized contact pressure, when reported by the platform.
    pub pressure: Option<f64>,
    /// Normalized tablet barrel pressure in the range -1 to 1.
    pub tangential_pressure: Option<f64>,
    /// Tablet tilt around the surface Y-Z plane, in degrees.
    pub tilt_x: Option<f64>,
    /// Tablet tilt around the surface X-Z plane, in degrees.
    pub tilt_y: Option<f64>,
    /// Clockwise tablet-tool rotation in degrees.
    pub twist: Option<f64>,
    /// Touch contact geometry when provided by the platform.
    pub touch_geometry: TouchGeometry,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Pointer event in logical window or widget-local coordinates.
pub struct PointerEvent {
    /// Interaction phase.
    pub phase: PointerPhase,
    /// Pointer position in the receiver's documented coordinate space.
    pub position: Point,
    /// Button changed by this event, if any.
    pub button: Option<PointerButton>,
    /// DOM-compatible bit layout is deliberately not required here. This is a
    /// native set owned by the shell; adapters translate it at their boundary.
    pub buttons: u32,
    /// Keyboard modifiers active for the event.
    pub modifiers: Modifiers,
    /// Pointer identity, category, and optional contact/tool measurements.
    pub properties: PointerProperties,
}

impl PointerEvent {
    /// A native touch contact. Press/release transitions report the changed
    /// button, while movement only reports the current pressed mask.
    pub fn touch(phase: PointerPhase, position: Point, id: PointerId, primary: bool) -> Self {
        Self {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
            modifiers: Modifiers::empty(),
            properties: PointerProperties {
                id,
                primary,
                pointer_type: PointerType::Touch,
                ..Default::default()
            },
        }
    }

    /// Cancel a native contact. No mouse button is reported as still down.
    pub fn cancel(position: Point, properties: PointerProperties, modifiers: Modifiers) -> Self {
        Self {
            position,
            properties,
            modifiers,
            phase: PointerPhase::Cancel,
            button: None,
            buttons: 0,
        }
    }

    /// Release capture without losing the last position or the device identity.
    pub fn cancelled(self) -> Self {
        Self::cancel(self.position, self.properties, self.modifiers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Pixel-normalized wheel or trackpad event.
pub struct WheelEvent {
    /// Pointer position in the receiver's documented coordinate space.
    pub position: Point,
    /// Horizontal logical-pixel delta.
    pub delta_x: f64,
    /// Vertical logical-pixel delta.
    pub delta_y: f64,
    /// Whether the native source reported discrete lines or precise pixels.
    pub delta_mode: WheelDeltaMode,
    /// Native scroll lifecycle phase.
    pub phase: GesturePhase,
    /// Keyboard modifiers active for the event.
    pub modifiers: Modifiers,
}

impl WheelEvent {
    /// A discrete scroll update. Continuous trackpads can override the phase.
    /// The adapter is responsible for normalizing deltas to logical pixels.
    pub fn new(position: Point, [delta_x, delta_y]: [f64; 2], delta_mode: WheelDeltaMode) -> Self {
        Self {
            position,
            delta_x,
            delta_y,
            delta_mode,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }
    }

    plico::builder_setters! {
        /// Set the native gesture phase, including a final zero-delta update.
        phase(phase: GesturePhase);
        /// Include the modifiers held during the scroll.
        modifiers(modifiers: Modifiers);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Native granularity of a wheel delta.
pub enum WheelDeltaMode {
    /// A discrete mouse-wheel notch, normalized to logical pixels by the shell.
    Line,
    /// A precise trackpad or high-resolution wheel delta in logical pixels.
    Pixel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Lifecycle phase shared by native continuous gestures.
pub enum GesturePhase {
    /// The gesture has started.
    Started,
    /// The gesture changed since its previous update.
    Changed,
    /// The gesture ended normally.
    Ended,
    /// The platform cancelled the gesture.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Native trackpad or touchscreen gesture kept independent from DOM events.
pub enum GestureEvent {
    /// Relative magnification; positive values zoom in.
    Pinch {
        /// Canvas-local focal point when supplied by the host.
        position: Option<Point>,
        /// Relative magnification since the previous update.
        delta: f64,
        /// Current gesture lifecycle phase.
        phase: GesturePhase,
    },
    /// Relative translation in logical window pixels.
    Pan {
        /// Canvas-local position at the start of the gesture, when known.
        position: Option<Point>,
        /// Horizontal logical-pixel change.
        delta_x: f64,
        /// Vertical logical-pixel change.
        delta_y: f64,
        /// Current gesture lifecycle phase.
        phase: GesturePhase,
    },
    /// Relative counter-clockwise rotation in degrees.
    Rotation {
        /// Canvas-local position at the start of the gesture, when known.
        position: Option<Point>,
        /// Relative counter-clockwise rotation in degrees.
        delta: f64,
        /// Current gesture lifecycle phase.
        phase: GesturePhase,
    },
    /// Fingers resting on a touchpad, independently of clicks and scrolling.
    Hold {
        /// The logical position at which the hold started, when supplied.
        position: Option<Point>,
        /// Number of fingers reported by the platform at the start.
        fingers: Option<u32>,
        /// Start, end or cancellation of the hold.
        phase: GesturePhase,
    },
    /// Platform smart-zoom/double-tap gesture.
    DoubleTap,
    /// Force-touch pressure and platform click stage.
    Pressure {
        /// Normalized force in the inclusive range zero to one.
        pressure: f64,
        /// Platform click stage.
        stage: i64,
    },
}

impl GestureEvent {
    /// The gesture's original position in the current coordinate space.
    pub fn position(self) -> Option<Point> {
        match self {
            Self::Pinch { position, .. }
            | Self::Pan { position, .. }
            | Self::Rotation { position, .. }
            | Self::Hold { position, .. } => position,
            _ => None,
        }
    }

    /// Transform the known gesture origin while retaining relative motion.
    pub fn map_position(&mut self, map: impl FnOnce(Point) -> Point) {
        match self {
            Self::Pinch { position, .. }
            | Self::Pan { position, .. }
            | Self::Rotation { position, .. }
            | Self::Hold { position, .. } => *position = position.map(map),
            _ => {}
        }
    }
}

pub use plico::AppLifecycleEvent;

/// Platform input-method lifecycle delivered to the focused native widget.
/// Cursor offsets and delete ranges are UTF-8 byte offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// Select a replacement target in the committed document, in UTF-16 units.
    /// Precedes the corresponding preedit or commit in the same client session.
    SelectRange(std::ops::Range<usize>),
    /// Platform text input was enabled for the focused control.
    Enabled,
    /// Replace the active preedit text without committing it.
    Preedit {
        /// Current preedit string.
        text: String,
        /// Selected byte range within `text`, if supplied by the IME.
        cursor: Option<(usize, usize)>,
    },
    /// Replace the composition with input-method decorations on individual spans.
    StyledPreedit {
        /// Current composing text.
        text: String,
        /// Selected byte endpoints within the composition.
        cursor: Option<(usize, usize)>,
        /// Decorations in composing-text byte coordinates.
        spans: Vec<crate::preedit::PreeditSpan>,
    },
    /// Commit text and finish the active composition.
    Commit(String),
    /// Commit a result and apply the selection relative to the inserted text.
    CommitWithSelection {
        /// Committed text, which can be empty for a selection-only update.
        text: String,
        /// Post-insertion selection offsets supplied by the input method.
        selection: plico::ImeCommitSelection,
    },
    /// Delete UTF-8 bytes around the insertion point before the next update.
    DeleteSurrounding {
        /// Bytes immediately before the insertion point.
        before_bytes: usize,
        /// Bytes immediately after the insertion point.
        after_bytes: usize,
    },
    /// Delete an exact UTF-8 range relative to the active end of the selection.
    DeleteRange {
        /// Signed byte offset from the caret to the start of the deletion.
        offset: isize,
        /// Number of bytes to delete.
        length: usize,
    },
    /// Platform text input was disabled for the control.
    Disabled,
}

/// Input from a tablet's separate pad, identified for its connected lifetime.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabletPadEvent {
    /// Host-local device identifier.
    pub device: u64,
    /// Control or focus change on this pad.
    pub control: TabletPadControl,
}

impl TabletPadEvent {
    /// Keep device state and cancellation when a modal surface owns input.
    pub fn through_modal(self) -> Option<Self> {
        use TabletPadControl::*;
        let control = match self.control {
            Focus(_) | Mode { .. } | ButtonCancelled { .. } => self.control,
            Button {
                index,
                pressed: false,
            } => ButtonCancelled { index },
            Ring {
                index,
                phase: GesturePhase::Ended | GesturePhase::Cancelled,
                ..
            } => Ring {
                index,
                phase: GesturePhase::Cancelled,
                degrees: None,
            },
            Strip {
                index,
                phase: GesturePhase::Ended | GesturePhase::Cancelled,
                ..
            } => Strip {
                index,
                phase: GesturePhase::Cancelled,
                position: None,
            },
            _ => return None,
        };
        Some(Self { control, ..self })
    }
}

/// Tablet pad controls, separate from pen and keyboard input.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum TabletPadControl {
    /// Pad focus entered or left the window. Clear any held buttons on loss.
    Focus(bool),
    /// Physical pad button state.
    Button {
        /// Zero-based, pad-wide button number.
        index: u32,
        /// Whether the button was pressed.
        pressed: bool,
    },
    /// Clear a held button after input was intercepted.
    ButtonCancelled {
        /// Zero-based, pad-wide button number.
        index: u32,
    },
    /// Absolute touch ring, in clockwise degrees.
    Ring {
        /// Zero-based, pad-wide ring number.
        index: usize,
        /// Contact lifecycle.
        phase: GesturePhase,
        /// Angle for a start or update.
        degrees: Option<f64>,
    },
    /// Absolute touch strip, normalized from 0 to 1.
    Strip {
        /// Zero-based, pad-wide strip number.
        index: usize,
        /// Contact lifecycle.
        phase: GesturePhase,
        /// Position for a start or update.
        position: Option<f64>,
    },
    /// Relative dial, in logical detents.
    Dial {
        /// Zero-based, pad-wide dial number.
        index: usize,
        /// Signed movement, including fractional detents.
        detents: f64,
    },
    /// Mode change for a group of controls on the pad.
    Mode {
        /// Zero-based group number.
        group: usize,
        /// Zero-based active mode.
        mode: u32,
    },
}

/// A directional focus transfer between a host and an embedded platform view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddedViewFocus {
    /// Resource receiving or returning the keyboard focus.
    pub key: crate::platform::EmbeddedViewKey,
    /// True when traversing in reverse with Shift+Tab.
    pub backwards: bool,
}

#[derive(Debug, Clone, PartialEq)]
/// Input and window-state events delivered to a frame source or widget.
pub enum UiEvent {
    /// Application activation requested through the Dock.
    Reopen {
        /// Whether AppKit already has visible windows.
        visible: bool,
    },
    /// Native open requests, including file URLs. Treat URLs as untrusted input.
    OpenUrls(Vec<String>),
    /// Android predictive navigation preview. System Back commits separately.
    BackGesture(plico::BackGesture),
    /// Operating-system application lifecycle notification.
    AppLifecycle(AppLifecycleEvent),
    /// Authoritative physical modifier-key state changed.
    ModifiersChanged(Modifiers),
    /// Pointer movement or button transition.
    Pointer(PointerEvent),
    /// Mouse displacement while a pointer lock is active.
    RelativeMotion(plico::RelativeMotion),
    /// Native tablet pad control or focus change.
    TabletPad(TabletPadEvent),
    /// Wheel or trackpad scrolling.
    Wheel(WheelEvent),
    /// Native trackpad or touchscreen gesture.
    Gesture(GestureEvent),
    /// Physical/logical keyboard transition.
    Key(KeyEvent),
    /// Text committed outside an IME composition.
    TextInput(String),
    /// Input-method lifecycle event.
    Ime(ImeEvent),
    /// Text returned by an asynchronous clipboard read.
    Paste(String),
    /// Element-level focus transition.
    Focus(bool),
    /// Sequential focus traversal left the first or last element of a native view.
    EmbeddedViewTabExit(EmbeddedViewFocus),
    /// Native drag and drop offer, negotiation, or result.
    NativeDrag(crate::NativeDragEvent),
    /// Native window size, scale, or focus state changed.
    WindowMetrics(WindowMetrics),
}

impl UiEvent {
    /// Synthetic logical key press without a physical key code.
    pub fn key_down(key: impl Into<String>, modifiers: Modifiers) -> Self {
        Self::Key(KeyEvent::logical(KeyPhase::Down, key, modifiers))
    }

    /// Replace uncommitted IME text. The optional cursor endpoints are byte
    /// offsets in the preedit string and retain the selection direction.
    pub fn ime_preedit(text: impl Into<String>, cursor: Option<(usize, usize)>) -> Self {
        Self::Ime(ImeEvent::Preedit {
            text: text.into(),
            cursor,
        })
    }

    /// Commit text through the input method, distinct from ordinary key input.
    pub fn ime_commit(text: impl Into<String>) -> Self {
        Self::Ime(ImeEvent::Commit(text.into()))
    }

    /// Mouse input with default pointer identity and no tool measurements.
    pub fn mouse(
        phase: PointerPhase,
        position: Point,
        button: Option<PointerButton>,
        buttons: u32,
        modifiers: Modifiers,
    ) -> Self {
        Self::Pointer(PointerEvent {
            phase,
            position,
            button,
            buttons,
            modifiers,
            properties: Default::default(),
        })
    }

    /// Synthetic touch contact in the test host's pointer namespace.
    /// The primary contact emulates the primary button, while all active
    /// contacts contribute a pressed button mask until release or cancellation.
    pub fn touch(phase: PointerPhase, position: Point, contact: u32, primary: bool) -> Self {
        let mut event =
            PointerEvent::touch(phase, position, PointerId { lo: contact, hi: 0 }, primary);
        // Synthetic contacts also identify their primary button on drag samples.
        event.button = primary.then_some(PointerButton::Primary);
        Self::Pointer(event)
    }

    /// Move the mouse without pressed buttons or modifiers.
    pub fn mouse_move(position: Point) -> Self {
        Self::mouse(PointerPhase::Move, position, None, 0, Modifiers::empty())
    }

    /// A single-button click sequence. A move before the press is a hover;
    /// use `mouse_drag` for motion with the primary button already held.
    pub fn mouse_button(
        phase: PointerPhase,
        position: Point,
        button: PointerButton,
        modifiers: Modifiers,
    ) -> Self {
        use PointerPhase::{Down, Up};
        Self::mouse(
            phase,
            position,
            matches!(phase, Down | Up).then_some(button),
            if phase == Down { button.mask() } else { 0 },
            modifiers,
        )
    }

    /// One phase of a primary mouse drag. Moves keep the button held,
    /// while cancellation and window exit report no active buttons.
    pub fn mouse_drag(phase: PointerPhase, position: Point, modifiers: Modifiers) -> Self {
        let primary = PointerButton::Primary;
        if phase == PointerPhase::Move {
            Self::mouse(phase, position, None, primary.mask(), modifiers)
        } else {
            Self::mouse_button(phase, position, primary, modifiers)
        }
    }

    /// Primary button down and up at the same point, without modifiers.
    /// Dispatch each separately so the host can flush input between phases.
    pub fn click(position: Point) -> [Self; 2] {
        [PointerPhase::Down, PointerPhase::Up]
            .map(|phase| Self::mouse_drag(phase, position, Modifiers::empty()))
    }

    /// Synthesize a precise scroll update without modifiers.
    pub fn scroll_pixels(position: Point, delta: [f64; 2]) -> Self {
        Self::scroll(position, delta, WheelDeltaMode::Pixel)
    }

    /// A scroll update without modifiers. Both deltas are in logical pixels.
    pub fn scroll(position: Point, delta: [f64; 2], mode: WheelDeltaMode) -> Self {
        Self::Wheel(WheelEvent::new(position, delta, mode))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// Synchronous effects requested while handling a [`UiEvent`].
pub struct EventResponse {
    /// Whether the source consumed the event.
    pub handled: bool,
    /// Whether the next frame may differ and should be scheduled.
    pub request_redraw: bool,
    /// Suppress the committed text paired with the current physical key.
    /// This is intentionally independent from `handled`: JS key listeners
    /// must not accidentally swallow text input.
    pub consume_key_text: bool,
    /// `Some(true)` enables platform text input/IME; `Some(false)` disables it.
    /// `None` leaves the current window setting unchanged.
    pub text_input: Option<bool>,
    /// Clipboard operation to execute after event dispatch.
    pub clipboard: Option<ClipboardRequest>,
    /// Accepted representations and actions for a native drag query.
    /// An empty acceptance rejects the drag. None leaves it to the window host.
    pub native_drop: Option<crate::DropAcceptance>,
    /// Transfer initiated by this pointer event, while the native seat still owns the press.
    pub start_native_drag: Option<crate::NativeDragRequest>,
    /// Move the keyboard into the native view at the selected Tab stop.
    pub embedded_view_focus: Option<EmbeddedViewFocus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Clipboard operation requested synchronously by event handling.
pub enum ClipboardRequest {
    /// Replace clipboard text.
    Write(String),
    /// Write multiple representations of the same clipboard item.
    WriteContent(Box<crate::platform::ClipboardContent>),
    /// Read text and later deliver it as [`UiEvent::Paste`].
    Read,
    /// Deliver an empty paste event when the clipboard has no text.
    ReadIncludingEmpty,
}

/// Thread-safe callback used by asynchronous producers to wake the native
/// application loop.
pub type WakeCallback = Arc<dyn Fn() + Send + Sync>;

/// Per-frame render-stage timings, as an exponential moving average (so a
/// live overlay isn't dominated by a single slow frame). Reported to the host
/// each frame for a perf overlay
/// (`useHost().diagnostics.frameStats()`). All timing is captured at the app/shell seam.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    /// Text requests during the application build, excluding the performance HUD.
    pub text: crate::text::TextFrameStats,
    /// Actual native monitor refresh rate, when requested and available.
    pub display_refresh_hz: Option<f64>,
    /// Total frame-source construction time in milliseconds.
    pub build_frame_ms: f64,
    /// Guest JavaScript frame callback time in milliseconds.
    pub js_tick_ms: f64,
    /// Backend-neutral scene assembly time in milliseconds.
    pub scene_ms: f64,
    /// Renderer submission and presentation time in milliseconds, or zero when
    /// the active native toolkit does not expose a reliable completion time.
    pub present_ms: f64,
    /// Raw build sample for the most recently completed frame. Unlike
    /// [`Self::build_frame_ms`], this is not blended and can be correlated
    /// with the other `sample_*` fields.
    pub sample_build_frame_ms: f64,
    /// Raw scene-assembly sample for the most recently completed frame.
    pub sample_scene_ms: f64,
    /// Raw presentation sample for the most recently completed frame.
    pub sample_present_ms: f64,
    /// Application declaration time in the most recently completed frame.
    /// Zero means that the retained declaration tree was reused.
    pub sample_declaration_ms: f64,
    /// Retained-backend synchronization time in the most recently completed frame.
    pub sample_sync_ms: f64,
    /// Retained-backend layout, flatten and presentation-update time in the
    /// most recently completed frame.
    pub sample_backend_ms: f64,
    /// Declaration settle passes in the most recently completed frame.
    pub declaration_passes: u64,
    /// Taffy layout runs in the most recently completed frame.
    pub layout_runs: u64,
    /// Retained nodes visited while flattening in the most recently completed frame.
    pub flatten_visits: u64,
    /// Commands in the backend-neutral scene submitted by the latest frame.
    pub scene_commands: u64,
    /// Whether the latest frame reused its complete backend-neutral scene.
    pub scene_reused: bool,
    /// CPU time building the renderer's instance stream.
    pub prepare_ms: f64,
    /// CPU time in instance and frame-uniform uploads.
    pub upload_ms: f64,
    /// CPU time recording render passes and blits.
    pub encode_ms: f64,
    /// CPU time submitting command buffers.
    pub submit_ms: f64,
    /// Queue submissions issued for the latest frame.
    pub submissions: u64,
    /// Command buffers in the latest queue submission.
    pub command_buffers: u64,
    /// Blocking GPU wait for offscreen readback; zero for window presentation.
    pub wait_ms: f64,
    /// Bytes uploaded for the instance stream and frame uniforms.
    pub upload_bytes: u64,
    /// Instances prepared across the root scene and child layers.
    pub instances: u64,
    /// Instanced scene draw calls, including damage-scissor replays.
    pub draw_calls: u64,
    /// Raw renderer budget for the latest successfully submitted frame.
    /// The sibling timing fields remain exponential moving averages for the HUD.
    pub sample_renderer: FrameBudgetSample,
    /// GPU frame time when timestamp queries are enabled. `None` when the
    /// backend does not report it. Blended like the other timings; the first
    /// sample is kept at full weight.
    pub gpu_ms: Option<f64>,
    /// Backend-reported damage fraction for the last successful frame.
    /// Wgpu reports the estimated dirty area before choosing full or partial
    /// redraw. `None` means the backend does not report damage.
    pub damage_coverage: Option<f64>,
    /// Number of retained nodes in the frame.
    pub node_count: usize,
    /// Logical viewport width.
    pub viewport_w: u32,
    /// Logical viewport height.
    pub viewport_h: u32,
}

/// An atomically reserved screenshot artifact fulfilled through its open file.
pub struct ScreenshotRequest {
    /// Stable identity and user-visible location of the capture.
    pub path: PathBuf,
    /// Reserved destination handle; renderers must not reopen `path`.
    pub file: std::fs::File,
}

/// Renderer work for one frame, blended into [`FrameStats`].
///
/// wgpu's GPU timing spans root rendering and the final window blit, when
/// present. Offscreen capture ends GPU timing before the pixel readback copy.
/// Separate image mip prefixes are reflected in the command buffer count.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct FrameBudgetSample {
    /// CPU time building the instance stream.
    pub prepare_ms: f64,
    /// CPU time in instance and frame-uniform uploads.
    pub upload_ms: f64,
    /// CPU time recording render passes and blits.
    pub encode_ms: f64,
    /// CPU time submitting command buffers.
    pub submit_ms: f64,
    /// Queue submissions issued for this frame.
    pub submissions: u64,
    /// Command buffers in this frame's queue submission.
    pub command_buffers: u64,
    /// Blocking GPU wait for offscreen readback; zero for window presentation.
    pub wait_ms: f64,
    /// GPU frame time, when the backend reports timestamps.
    pub gpu_ms: Option<f64>,
    /// Bytes uploaded for the instance stream and frame uniforms.
    pub upload_bytes: u64,
    /// Instances prepared across the root scene and child layers.
    pub instances: u64,
    /// Instanced scene draw calls, including damage-scissor replays.
    pub draw_calls: u64,
    /// Scene color passes, including isolated layers.
    pub passes: u64,
    /// Isolated-layer texture payload charged to this frame.
    pub layer_bytes: u64,
    /// Output pixels written across both axes of foreground Gaussian filtering.
    pub foreground_filter_pixels: u64,
    /// Nominal Gaussian taps over those pixels, including transparent edges.
    pub foreground_filter_samples: u64,
    /// Non-backdrop custom-effect target payload used by this frame.
    pub effect_bytes: u64,
    /// Backdrop snapshots copied by this frame.
    pub backdrop_copies: u64,
    /// Additional area-reduction and Gaussian backdrop-filter passes.
    pub backdrop_mip_passes: u64,
    /// Output pixels written across backdrop filter passes, excluding snapshot copies.
    pub backdrop_filter_pixels: u64,
    /// Transient backdrop texture payload used by this frame.
    pub backdrop_bytes: u64,
    /// Physical backdrop texture resources used this frame; an array counts once.
    pub backdrop_textures: u64,
    /// Backdrop readers served from same-stage snapshot arrays.
    pub backdrop_shared_reads: u64,
    /// Physical pixels admitted by backdrop-effect scissors.
    pub backdrop_effect_pixels: u64,
}

impl FrameStats {
    const ALPHA: f64 = 0.1;

    /// Blend the renderer's CPU stages and GPU time into their EMAs and store
    /// this frame's raw counts.
    pub fn apply_budget(&mut self, budget: FrameBudgetSample) {
        let prev = 1.0 - Self::ALPHA;
        self.prepare_ms = self.prepare_ms * prev + budget.prepare_ms * Self::ALPHA;
        self.upload_ms = self.upload_ms * prev + budget.upload_ms * Self::ALPHA;
        self.encode_ms = self.encode_ms * prev + budget.encode_ms * Self::ALPHA;
        self.submit_ms = self.submit_ms * prev + budget.submit_ms * Self::ALPHA;
        self.wait_ms = self.wait_ms * prev + budget.wait_ms * Self::ALPHA;
        self.gpu_ms = match (self.gpu_ms, budget.gpu_ms) {
            (Some(current), Some(sample)) => Some(current * prev + sample * Self::ALPHA),
            (None, sample) => sample,
            (current, None) => current,
        };
        self.upload_bytes = budget.upload_bytes;
        self.submissions = budget.submissions;
        self.command_buffers = budget.command_buffers;
        self.instances = budget.instances;
        self.draw_calls = budget.draw_calls;
        self.sample_renderer = budget;
    }

    /// Blend this frame's raw samples into the EMA and refresh the node count.
    pub fn update(
        &mut self,
        build_frame_ms: f64,
        scene_ms: f64,
        present_ms: f64,
        node_count: usize,
    ) {
        // A frame without a successful renderer submission must not expose the
        // previous frame's raw budget as if it belonged to this one.
        self.sample_renderer = FrameBudgetSample::default();
        let prev = 1.0 - Self::ALPHA;
        self.build_frame_ms = self.build_frame_ms * prev + build_frame_ms * Self::ALPHA;
        self.scene_ms = self.scene_ms * prev + scene_ms * Self::ALPHA;
        self.present_ms = self.present_ms * prev + present_ms * Self::ALPHA;
        self.sample_build_frame_ms = build_frame_ms;
        self.sample_scene_ms = scene_ms;
        self.sample_present_ms = present_ms;
        self.node_count = node_count;
    }
}

impl EventResponse {
    /// Response for an event the source did not consume.
    pub const IGNORED: Self = Self {
        handled: false,
        request_redraw: false,
        consume_key_text: false,
        text_input: None,
        clipboard: None,
        native_drop: None,
        start_native_drag: None,
        embedded_view_focus: None,
    };

    /// Consume an event and request a new frame.
    pub const fn handled() -> Self {
        Self {
            handled: true,
            request_redraw: true,
            ..Self::IGNORED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_touch_separates_contact_lifetime_from_button_transitions() {
        use PointerPhase::*;
        let id = PointerId { lo: 3, hi: 1 };
        let position = Point::new(12.5, 9.);
        for (phase, changed, held) in [
            (Down, true, 1),
            (Move, false, 1),
            (Up, true, 0),
            (Cancel, false, 0),
        ] {
            let contact = PointerEvent::touch(phase, position, id, false);
            assert_eq!(contact.properties.pointer_type, PointerType::Touch);
            assert_eq!(contact.properties.id, id);
            assert!(!contact.properties.primary);
            assert_eq!(contact.button, changed.then_some(PointerButton::Primary));
            assert_eq!(contact.buttons, held);
        }
    }

    #[test]
    fn synthetic_clicks_share_native_masks_and_preserve_other_buttons() {
        use PointerButton::*;
        for (button, mask) in [
            (Primary, 1),
            (Auxiliary, 2),
            (Secondary, 4),
            (Other(3), 8),
            (Other(32), 0),
        ] {
            let mut held = 16;
            for pressed in [true, false] {
                let phase = button.transition(&mut held, pressed);
                let UiEvent::Pointer(event) =
                    UiEvent::mouse_button(phase, Point::new(0., 0.), button, Modifiers::SHIFT)
                else {
                    unreachable!()
                };
                assert_eq!(event.buttons, if pressed { mask } else { 0 });
                assert_eq!(event.button, Some(button));
                assert_eq!(event.modifiers, Modifiers::SHIFT);
                assert_eq!(held, event.buttons | 16);
            }
        }
    }

    #[test]
    fn frame_budget_blends_stages_and_keeps_raw_counts() {
        let mut stats = FrameStats::default();
        stats.apply_budget(FrameBudgetSample {
            prepare_ms: 4.0,
            upload_ms: 2.0,
            encode_ms: 1.0,
            submit_ms: 3.0,
            submissions: 1,
            command_buffers: 1,
            wait_ms: 0.0,
            gpu_ms: Some(8.0),
            upload_bytes: 4096,
            instances: 700,
            draw_calls: 90,
            passes: 4,
            backdrop_textures: 2,
            backdrop_shared_reads: 7,
            backdrop_effect_pixels: 1234,
            ..FrameBudgetSample::default()
        });
        assert!((stats.prepare_ms - 0.4).abs() < 1e-9);
        assert!((stats.upload_ms - 0.2).abs() < 1e-9);
        assert!((stats.encode_ms - 0.1).abs() < 1e-9);
        assert!((stats.submit_ms - 0.3).abs() < 1e-9);
        // The first GPU sample bootstraps the average at full weight.
        assert_eq!(stats.gpu_ms, Some(8.0));
        assert_eq!(stats.upload_bytes, 4096);
        assert_eq!(stats.submissions, 1);
        assert_eq!(stats.command_buffers, 1);
        assert_eq!(stats.instances, 700);
        assert_eq!(stats.draw_calls, 90);
        assert_eq!(stats.sample_renderer.prepare_ms, 4.0);
        assert_eq!(stats.sample_renderer.gpu_ms, Some(8.0));
        assert_eq!(stats.sample_renderer.passes, 4);
        assert_eq!(stats.sample_renderer.backdrop_textures, 2);
        assert_eq!(stats.sample_renderer.backdrop_shared_reads, 7);
        assert_eq!(stats.sample_renderer.backdrop_effect_pixels, 1234);

        stats.apply_budget(FrameBudgetSample {
            prepare_ms: 0.0,
            upload_ms: 0.0,
            encode_ms: 0.0,
            submit_ms: 0.0,
            submissions: 2,
            command_buffers: 3,
            wait_ms: 0.0,
            gpu_ms: None,
            upload_bytes: 2048,
            instances: 10,
            draw_calls: 2,
            ..FrameBudgetSample::default()
        });
        assert!((stats.prepare_ms - 0.36).abs() < 1e-9);
        // A backend without timestamps keeps the previous GPU average.
        assert_eq!(stats.gpu_ms, Some(8.0));
        assert_eq!(stats.upload_bytes, 2048);
        assert_eq!(stats.command_buffers, 3);
        assert_eq!(stats.sample_renderer.command_buffers, 3);
        assert_eq!(stats.sample_renderer.prepare_ms, 0.0);

        stats.update(1.0, 1.0, 1.0, 1);
        assert_eq!(stats.sample_renderer, FrameBudgetSample::default());
    }

    #[test]
    fn frame_update_keeps_a_raw_correlated_sample_beside_the_ema() {
        let mut stats = FrameStats::default();
        stats.update(10.0, 4.0, 2.0, 12);
        assert_eq!(stats.sample_build_frame_ms, 10.0);
        assert_eq!(stats.sample_scene_ms, 4.0);
        assert_eq!(stats.sample_present_ms, 2.0);
        assert!((stats.build_frame_ms - 1.0).abs() < 1e-9);

        stats.update(2.0, 1.0, 0.5, 8);
        assert_eq!(stats.sample_build_frame_ms, 2.0);
        assert_eq!(stats.sample_scene_ms, 1.0);
        assert_eq!(stats.sample_present_ms, 0.5);
        assert_eq!(stats.node_count, 8);
    }
}
