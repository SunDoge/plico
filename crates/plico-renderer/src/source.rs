//! The frame-producer contract a host implements to drive a native window or browser canvas.
//!
//! Sources own layout and provide scene commands to the host. Hosts use
//! `has_anim` to decide whether to keep redrawing or wait for another event.

#![warn(missing_docs)]

use peniko::Color;

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;
use web_time::Instant;

use crate::Scene;
use crate::style::CursorStyle;
use crate::text::TextContext;

/// Cloneable renderer-owned context offered to framework media widgets.
///
/// The renderer-neutral contract deliberately exposes only typed downcasting:
/// ordinary applications never need this value, while framework crates can
/// recognize the context type of a backend they integrate with.
#[derive(Clone)]
pub struct GpuContext {
    backend: &'static str,
    value: Arc<dyn Any + Send + Sync>,
}

impl GpuContext {
    /// Wrap one backend-specific context.
    pub fn new<T: Any + Send + Sync>(backend: &'static str, value: T) -> Self {
        Self {
            backend,
            value: Arc::new(value),
        }
    }

    /// Stable backend name, such as `wgpu`.
    pub const fn backend(&self) -> &'static str {
        self.backend
    }

    /// Borrow the backend-specific context when its concrete type matches.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.value.downcast_ref()
    }
}

impl std::fmt::Debug for GpuContext {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GpuContext")
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

/// Platform-facing IME snapshot produced by a focused text widget.
#[derive(Clone, Debug, PartialEq)]
pub struct ImeState {
    /// Stable identity of the focused text client for the lifetime of its host node.
    ///
    /// The platform adapter uses this to restart an active IME session when
    /// focus moves directly between two editors. Keeping the same OS session
    /// can otherwise carry an unfinished preedit into the new editor.
    pub client_id: u64,
    /// Candidate exclusion area as [left, top, right, bottom] in window-logical coordinates.
    pub cursor_area: [f64; 4],
    /// Committed text around the caret, excluding active preedit text.
    pub surrounding_text: String,
    /// Caret byte offset within `surrounding_text`.
    pub surrounding_cursor: usize,
    /// Selection anchor byte offset within `surrounding_text`.
    pub surrounding_anchor: usize,
    /// Selection range in UTF-16 code units.
    pub selection_utf16: std::ops::Range<usize>,
    /// Whether the moving end precedes the fixed end.
    pub selection_reversed: bool,
    /// Active preedit range in UTF-16 code units.
    pub marked_range_utf16: Option<std::ops::Range<usize>>,
    /// Semantic input purpose used by the platform keyboard/IME.
    pub purpose: crate::WidgetImePurpose,
    /// Whether the editor accepts line breaks.
    pub multiline: bool,
    /// Whether completion suggestions are desirable.
    pub completion: bool,
    /// Whether spelling corrections are desirable.
    pub spellcheck: bool,
}

impl ImeState {
    /// Empty single-line text client with no selection or active composition.
    pub fn new(client_id: u64, cursor_area: [f64; 4]) -> Self {
        Self {
            client_id,
            cursor_area,
            surrounding_text: String::new(),
            surrounding_cursor: 0,
            surrounding_anchor: 0,
            selection_utf16: 0..0,
            selection_reversed: false,
            marked_range_utf16: None,
            purpose: crate::WidgetImePurpose::Normal,
            multiline: false,
            completion: false,
            spellcheck: false,
        }
    }
}

pub use crate::platform::event::*;
pub use crate::platform::{
    WindowCommand, WindowIcon, WindowInputMode, WindowLevel, WindowOptions, WindowResizeEdges,
};

/// Failure produced while a [`FrameSource`] constructs or encodes a frame.
///
/// The renderer contract owns the common error envelope so native shells can
/// drive heterogeneous sources through `dyn FrameSource`. Implementations keep
/// their typed errors at their direct API and convert only at this boundary.
#[derive(Debug, snafu::Snafu)]
#[snafu(display("frame construction failed: {message}"))]
pub struct FrameSourceError {
    message: String,
}

impl FrameSourceError {
    /// Wrap an implementation-specific frame diagnostic.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Retained UI producer consumed by the native shell.
///
/// All methods run on the UI thread. Background work communicates through
/// [`WakeCallback`] plus the polling/drain methods; it must never call into
/// layout, widgets, or the renderer directly.
pub trait FrameSource {
    /// Install or remove the live renderer context. Framework-owned media
    /// widgets use this to allocate resources on the window's actual device.
    fn set_gpu_context(&mut self, _context: Option<GpuContext>) {}

    /// Serialize the source's persisted-state storage for durable host
    /// persistence (MyGO's WindowStateStore contract: a host file holds every
    /// persisted value, saved at close and quit). None opts the source out.
    fn persisted_snapshot(&mut self) -> Option<Vec<u8>> {
        None
    }
    /// Replace persisted storage from host bytes before the first frame.
    /// Malformed input is rejected atomically and keeps the defaults.
    fn restore_persisted(&mut self, _bytes: &[u8]) {}

    /// Update native multi-click thresholds. Sources which perform their own
    /// click classification should consume these without reading OS settings.
    fn set_multi_click_settings(&mut self, _settings: MultiClickSettings) {}

    /// Commit state queued by a previous native event before another event is
    /// dispatched. This is distinct from painting: input ordering must remain
    /// correct even when several platform events arrive before the next vsync.
    fn prepare_for_event(&mut self, _tcx: &mut TextContext) -> Result<(), FrameSourceError> {
        Ok(())
    }

    /// Prepare layout required by a concrete input event before dispatching it.
    /// Most sources only need their regular event preparation.
    fn prepare_for_input(
        &mut self,
        tcx: &mut TextContext,
        _event: &UiEvent,
    ) -> Result<(), FrameSourceError> {
        self.prepare_for_event(tcx)
    }

    /// Prepare layout for a viewport without painting it. Preview and recipe
    /// drivers use this before resolving input targets.
    fn prepare_layout(
        &mut self,
        _text: &mut TextContext,
        _width: u32,
        _height: u32,
    ) -> Result<(), FrameSourceError> {
        Ok(())
    }

    /// The window can present these resources below its alpha-capable UI surface.
    /// Report the complete set for this window, including an empty set at teardown.
    fn set_embedded_view_underlays(&mut self, _views: &[crate::platform::EmbeddedViewKey]) {}

    /// Publish a frame for a composited embedded view. Hosts without a native
    /// child surface supply pixels here, in the same slot as an underlay.
    fn set_embedded_view_image(
        &mut self,
        _key: crate::platform::EmbeddedViewKey,
        _image: peniko::ImageData,
    ) {
    }

    /// Native underlays that can take sequential keyboard focus in the accepted frame.
    fn set_embedded_view_tab_stops(&mut self, _views: &[crate::platform::EmbeddedViewKey]) {}

    /// Placements for the openings encoded by the latest render, in paint order.
    fn composited_embedded_views(&self) -> Vec<crate::platform::EmbeddedViewPlacement> {
        Vec::new()
    }

    /// Embedded platform view geometry from the last committed frame, in paint order.
    fn embedded_view_placements(&self, _scale: f64) -> Vec<crate::platform::EmbeddedViewPlacement> {
        Vec::new()
    }

    /// Encode the application scene after layout.
    fn paint_scene(
        &mut self,
        scene: &mut Scene,
        _text: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) {
        scene.reset();
        let background = self.base_color();
        if background != Color::TRANSPARENT {
            scene.fill_transformed(
                kurbo::Affine::scale(scale),
                background,
                &kurbo::Rect::new(0., 0., f64::from(width), f64::from(height)),
            );
        }
    }

    /// Render one frame and report (node count, layout time, scene time).
    /// Retained sources can override this to paint their tree directly.
    fn render_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        (width, height): (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        tcx.set_native_paragraph_scale(scale);
        let start = Instant::now();
        self.prepare_layout(tcx, width, height)?;
        let build_ms = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        self.paint_scene(scene, tcx, (width, height), scale);
        Ok((0, build_ms, start.elapsed().as_secs_f64() * 1000.))
    }

    /// Render a possibly fractional logical viewport. Existing integer-only sources
    /// retain their checked render path for whole DIP sizes.
    fn render_logical_frame(
        &mut self,
        scene: &mut Scene,
        tcx: &mut TextContext,
        size: (f32, f32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        if ![size.0, size.1].iter().all(|v| {
            v.is_finite() && *v >= 0. && v.fract() == 0. && f64::from(*v) <= f64::from(u32::MAX)
        }) {
            return Err(FrameSourceError::new(
                "this frame source requires whole DIP viewport dimensions",
            ));
        }
        self.render_frame(scene, tcx, (size.0 as u32, size.1 as u32), scale)
    }
    /// Enable semantic snapshot production while a platform accessibility
    /// client is active. Sources should avoid accessibility tree work when
    /// this is false.
    fn set_semantics_enabled(&mut self, _enabled: bool) {}

    /// Return the latest immutable accessibility snapshot.
    ///
    /// Bounds are expressed in logical window coordinates.
    fn semantic_snapshot(&self) -> Option<Arc<SemanticSnapshot>> {
        None
    }

    /// Semantic targets for scripted input. Hosts may request these even
    /// when accessibility snapshot publication is disabled.
    fn input_semantics(&self) -> Option<Arc<SemanticSnapshot>> {
        self.semantic_snapshot()
    }

    /// Resolve a logical pointer position to the hit node and any enclosing
    /// context menu owner that also responds to a secondary click.
    fn pointer_target(
        &self,
        _position: Point,
        _button: PointerButton,
    ) -> Option<(u64, Option<u64>)> {
        None
    }

    /// Whether the primary button is still held by a retained input target.
    fn has_primary_pointer_capture(&self) -> bool {
        false
    }

    /// Resolve an assistive focus target to a native browser resource.
    fn embedded_view_for_semantic_focus(
        &self,
        target: u64,
    ) -> Option<crate::platform::EmbeddedViewKey> {
        self.semantic_snapshot()?.embedded_view_for_focus(target)
    }

    /// Drain polite accessibility announcements since the last publication.
    fn take_accessibility_announcements(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Route a platform accessibility action back into retained UI state.
    fn handle_semantic_action(&mut self, _action: SemanticAction) -> bool {
        false
    }

    /// Owner and exportable PRIMARY selection. Empty text releases this owner's offer.
    fn primary_selection(&self) -> Option<(u64, String)> {
        None
    }

    /// Stable identity of an editable target for asynchronous middle-button paste.
    fn primary_paste_target(&self, _at: Point) -> Option<u64> {
        None
    }

    /// Revalidate the target before moving the caret and inserting PRIMARY text.
    fn paste_primary(&mut self, _target: u64, _at: Point, _text: String) -> bool {
        false
    }

    /// Focused editor exclusion area for the platform IME candidate window,
    /// expressed in window-logical coordinates.
    fn ime_state(&self) -> Option<ImeState> {
        None
    }

    /// Return focused-editor text for a UTF-16 range.
    fn ime_text_for_range(&self, _range_utf16: std::ops::Range<usize>) -> Option<String> {
        None
    }

    /// Return focused-editor range bounds in window-logical coordinates.
    fn ime_bounds_for_range(&self, _range_utf16: std::ops::Range<usize>) -> Option<[f64; 4]> {
        None
    }

    /// Query text together with the UTF-16 range actually represented.
    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        self.ime_text_for_range(range)
            .map(|value| plico::ImeRangeResult {
                value,
                actual_range: None,
            })
    }

    /// Query geometry together with the UTF-16 range actually represented.
    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        self.ime_bounds_for_range(range)
            .map(|value| plico::ImeRangeResult {
                value,
                actual_range: None,
            })
    }

    /// Resolve a window-logical point to a focused-editor UTF-16 offset.
    fn ime_character_index_for_point(&self, _point: Point) -> Option<usize> {
        None
    }

    /// Pointer confinement for a focused window, where supported.
    fn pointer_constraint(&self) -> plico::PointerConstraint {
        plico::PointerConstraint::Free
    }

    /// Ask a supporting host to inhibit display idling while this window is visible.
    fn inhibit_display_idle(&self) -> bool {
        false
    }

    /// Cursor requested by the node currently under the pointer.
    fn pointer_cursor(&self) -> CursorStyle {
        CursorStyle::Default
    }

    /// Viewport background color.
    fn base_color(&self) -> Color;

    /// Whether to keep redrawing every vsync. Default `false` (static); a
    /// reactive source overrides to return true while it has pending rAF work.
    fn has_anim(&self) -> bool {
        false
    }

    /// Earliest deferred animation repaint. Unlike `has_anim`, this lets the
    /// event loop sleep until the next frame is actually needed.
    fn animation_deadline(&self) -> Option<Instant> {
        None
    }

    /// Install the host event-loop wake callback. Sources should call this
    /// only after background work has made progress that must be observed on
    /// the UI thread.
    fn set_wake_callback(&mut self, _wake: WakeCallback) {}

    /// Drain asynchronous completions after the event loop was woken. Returns
    /// whether the completion can have changed the next rendered frame.
    fn poll_async(&mut self) -> bool {
        false
    }

    /// Drain one typed desktop effect. Unlike render ops, effects represent
    /// OS interaction and may complete asynchronously at a later frame boundary.
    fn take_effect(&mut self) -> Option<crate::EffectRequest> {
        None
    }

    /// Deliver completion of a typed desktop effect at a frame boundary.
    fn complete_effect(&mut self, _completion: crate::EffectCompletion) {}

    /// Notify the source that the native window was asked to close.
    /// Return true to keep the window alive.
    fn close_requested(&mut self) -> bool {
        false
    }

    /// Dispatch a committed system back action through overlays first, then navigation history.
    /// An unhandled action lets the host return to the previous system task.
    fn system_back(&mut self) -> bool {
        for key in ["Escape", "BrowserBack"] {
            let event = |phase| {
                UiEvent::Key(crate::KeyEvent::logical(
                    phase,
                    key,
                    crate::Modifiers::empty(),
                ))
            };
            let handled = self.handle_event(event(crate::KeyPhase::Down)).handled;
            self.handle_event(event(crate::KeyPhase::Up));
            if handled {
                // A handler may consume Back without navigating. Release any preview;
                // a router that did navigate will continue from the release position.
                self.handle_event(UiEvent::BackGesture(crate::BackGesture::Cancelled));
                return true;
            }
        }
        self.handle_event(UiEvent::BackGesture(crate::BackGesture::Cancelled));
        false
    }

    /// Drain a native drag armed by a touch hold deadline between pointer events.
    fn take_native_drag(&mut self) -> Option<crate::NativeDragRequest> {
        None
    }

    /// Deliver a native Wabou event to the source.
    fn handle_event(&mut self, _event: UiEvent) -> EventResponse {
        EventResponse::IGNORED
    }

    /// Estimate how far ahead to sample visual motion on this surface.
    /// Hosts without display timing leave this at zero. Never advance input
    /// timestamps, logical clocks or timer deadlines by this amount.
    fn set_presentation_lead(&mut self, _lead: std::time::Duration) {}

    /// Receive the latest per-frame stage timings (EMA) for host-side perf
    /// tooling (e.g. a Host diagnostics overlay). Default: ignore.
    fn push_frame_stats(&mut self, _stats: &FrameStats) {}

    /// Query the monitor refresh rate for diagnostics while this source needs it.
    fn wants_display_refresh_rate(&self) -> bool {
        false
    }

    /// Add source-owned timing fields before native diagnostics consume them.
    /// Render backends fill build/scene/present; sources can add guest-runtime
    /// timing and the logical viewport without coupling the shell to QuickJS.
    fn augment_frame_stats(&self, _stats: &mut FrameStats) {}

    /// Can this type ever return a request from [Self::take_screenshot_request]?
    /// Hosts consult this before erasing a single source. Custom sources and
    /// forwarding adapters retain capture support unless they opt out.
    fn may_request_screenshots() -> bool
    where
        Self: Sized,
    {
        true
    }

    /// DevTools screenshot handshake. The shell renders its current scene to
    /// this path only when requested; normal frames pay no readback cost.
    fn take_screenshot_request(&mut self) -> Option<ScreenshotRequest> {
        None
    }

    /// Report completion of the last screenshot request.
    fn complete_screenshot(
        &mut self,
        _requested_path: &std::path::Path,
        _result: Result<PathBuf, String>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::{Modifiers, WindowInputMode, WindowLevel, WindowOptions};
    use crate::platform::WindowBackground;

    #[test]
    fn modifier_flags_match_host_protocol_bits() {
        let modifiers = Modifiers::SHIFT | Modifiers::ALT | Modifiers::META;
        assert_eq!(modifiers.bits(), 0b1101);
        assert!(modifiers.shift());
        assert!(!modifiers.control());
        assert!(modifiers.alt());
        assert!(modifiers.meta());
    }

    #[test]
    fn window_options_distinguish_requested_size_from_live_metrics() {
        let options = WindowOptions::new()
            .title("Inspector")
            .initial_inner_size(1440, 900)
            .min_inner_size(960, 600)
            .resizable(false)
            .decorations(false)
            .background(WindowBackground::Transparent)
            .window_level(WindowLevel::AlwaysOnTop)
            .input_mode(WindowInputMode::Passthrough);
        assert_eq!(options.title, "Inspector");
        assert_eq!(options.initial_inner_size, (1440, 900));
        assert_eq!(options.min_inner_size, Some((960, 600)));
        assert!(!options.resizable);
        assert!(!options.decorations);
        assert_eq!(options.background, WindowBackground::Transparent);
        assert_eq!(options.window_level, WindowLevel::AlwaysOnTop);
        assert_eq!(options.input_mode, WindowInputMode::Passthrough);
    }

    #[test]
    fn floating_overlay_requests_transparency_and_pointer_passthrough() {
        let options = WindowOptions::floating_overlay();
        assert_eq!(options.background, WindowBackground::Transparent);
        assert_eq!(options.window_level, WindowLevel::AlwaysOnTop);
        assert_eq!(options.input_mode, WindowInputMode::Passthrough);
        assert!(!options.decorations);
        assert!(!options.has_shadow);
        assert!(!options.activate_on_show);
    }

    #[test]
    fn primary_shortcut_uses_only_the_platform_modifier() {
        let expected = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        let other = if cfg!(target_os = "macos") {
            Modifiers::CONTROL
        } else {
            Modifiers::META
        };

        assert_eq!(Modifiers::PRIMARY, expected);
        assert!(expected.primary_shortcut());
        assert!((expected | Modifiers::SHIFT).primary_shortcut());
        assert!(!other.primary_shortcut());
        assert!(!(expected | other).primary_shortcut());
        assert!(!(expected | Modifiers::ALT).primary_shortcut());
    }
}
