//! Native application zoom, independent from OS pixel density.
use crate::{
    EventResponse, FrameSource, GestureEvent, KeyPhase, Scene, SemanticSnapshot, TextContext,
    UiEvent,
};
#[cfg(not(target_has_atomic = "64"))]
use portable_atomic::AtomicU64;
#[cfg(target_has_atomic = "64")]
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, atomic::Ordering};
struct ZoomState {
    factor: AtomicU64,
    wake: std::sync::Mutex<Option<crate::WakeCallback>>,
}
/// One window's shared native zoom setting. Values outside 50–300% are rejected.
#[derive(Clone)]
pub struct ZoomController(Arc<ZoomState>);
impl Default for ZoomController {
    fn default() -> Self {
        Self(Arc::new(ZoomState {
            factor: AtomicU64::new(1f64.to_bits()),
            wake: std::sync::Mutex::new(None),
        }))
    }
}
impl ZoomController {
    /// Current application zoom, where 1.0 means 100%.
    pub fn factor(&self) -> f64 {
        f64::from_bits(self.0.factor.load(Ordering::Acquire))
    }
    /// Returns false for invalid/out-of-range input. Setting a valid factor wakes its host.
    pub fn set(&self, factor: f64) -> bool {
        if !factor.is_finite() || !(0.5..=3.).contains(&factor) {
            return false;
        }
        if self.0.factor.swap(factor.to_bits(), Ordering::AcqRel) != factor.to_bits() {
            let wake = self.0.wake.lock().unwrap().clone();
            if let Some(wake) = wake {
                wake();
            }
        }
        true
    }
}
/// Scale viewport, rendering, input, semantics and IME geometry consistently.
pub struct ZoomSource {
    inner: Box<dyn FrameSource>,
    controller: ZoomController,
    zoom: f64,
    click_settings: crate::MultiClickSettings,
    window_metrics: Option<crate::WindowMetrics>,
}
impl ZoomSource {
    /// Wrap a frame source at 100% zoom with standard Ctrl +/-/0 shortcuts.
    pub fn new(inner: Box<dyn FrameSource>) -> Self {
        Self::with_controller(inner, ZoomController::default())
    }
    /// Share a controller with native host UI or a gallery demo.
    pub fn with_controller(inner: Box<dyn FrameSource>, controller: ZoomController) -> Self {
        Self {
            inner,
            controller,
            zoom: 1.,
            click_settings: Default::default(),
            window_metrics: None,
        }
    }
    /// Clone the native, resident zoom controller (never a serialized UI resource).
    pub fn controller(&self) -> ZoomController {
        self.controller.clone()
    }
    fn sync(&mut self) {
        let zoom = self.controller.factor();
        if self.zoom != zoom {
            self.zoom = zoom;
            self.forward_click_settings();
            if let Some(metrics) = self.window_metrics {
                self.inner
                    .handle_event(UiEvent::WindowMetrics(self.zoomed_metrics(metrics)));
            }
        }
    }
    fn forward_click_settings(&mut self) {
        self.inner
            .set_multi_click_settings(crate::MultiClickSettings {
                distance: self.click_settings.distance / self.zoom,
                ..self.click_settings
            });
    }
    fn viewport(&self, size: (u32, u32)) -> (u32, u32) {
        (
            (f64::from(size.0) / self.zoom).round().max(1.) as u32,
            (f64::from(size.1) / self.zoom).round().max(1.) as u32,
        )
    }
    fn zoomed_metrics(&self, mut metrics: crate::WindowMetrics) -> crate::WindowMetrics {
        (metrics.logical_width, metrics.logical_height) =
            self.viewport((metrics.logical_width, metrics.logical_height));
        metrics.scale_factor *= self.zoom;
        let [top, right, bottom, left] = metrics.safe_area.values().map(|v| v / self.zoom as f32);
        metrics.safe_area = plico::Edges::new(top, right, bottom, left);
        metrics
    }
    fn scale_drag_preview(&self, request: &mut crate::NativeDragRequest) {
        if let Some(preview) = &mut request.preview {
            let scale = |value| (f64::from(value) * self.zoom).round() as i32;
            preview.bounds = preview.bounds.map(scale);
            preview.grab = preview.grab.map(scale);
        }
    }

    fn scale_embedded_views(
        &self,
        mut placements: Vec<crate::platform::EmbeddedViewPlacement>,
    ) -> Vec<crate::platform::EmbeddedViewPlacement> {
        for placement in &mut placements {
            for value in placement
                .frame
                .iter_mut()
                .chain(&mut placement.clip)
                .chain(placement.covers.iter_mut().flatten())
            {
                *value *= self.zoom;
            }
        }
        placements
    }
}
impl FrameSource for ZoomSource {
    fn set_multi_click_settings(&mut self, settings: crate::MultiClickSettings) {
        self.click_settings = settings.normalized();
        if self.zoom != self.controller.factor() {
            self.sync();
        } else {
            self.forward_click_settings();
        }
    }
    // Persistence is the inner source's; zoom is presentation only.
    fn persisted_snapshot(&mut self) -> Option<Vec<u8>> {
        self.inner.persisted_snapshot()
    }
    fn restore_persisted(&mut self, bytes: &[u8]) {
        self.inner.restore_persisted(bytes);
    }
    fn prepare_for_event(&mut self, text: &mut TextContext) -> Result<(), crate::FrameSourceError> {
        self.inner.prepare_for_event(text)
    }
    fn prepare_for_input(
        &mut self,
        text: &mut TextContext,
        event: &UiEvent,
    ) -> Result<(), crate::FrameSourceError> {
        self.inner.prepare_for_input(text, event)
    }
    fn prepare_layout(
        &mut self,
        text: &mut TextContext,
        width: u32,
        height: u32,
    ) -> Result<(), crate::FrameSourceError> {
        self.sync();
        let (w, h) = self.viewport((width, height));
        self.inner.prepare_layout(text, w, h)
    }
    fn paint_scene(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) {
        self.inner
            .paint_scene(scene, text, self.viewport(size), scale * self.zoom)
    }
    fn render_frame(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), crate::FrameSourceError> {
        self.sync();
        self.inner
            .render_frame(scene, text, self.viewport(size), scale * self.zoom)
    }
    fn set_embedded_view_underlays(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.inner.set_embedded_view_underlays(views);
    }

    fn set_embedded_view_image(&mut self, key: plico::EmbeddedViewKey, image: peniko::ImageData) {
        self.inner.set_embedded_view_image(key, image);
    }

    fn set_embedded_view_tab_stops(&mut self, views: &[plico::EmbeddedViewKey]) {
        self.inner.set_embedded_view_tab_stops(views);
    }

    fn composited_embedded_views(&self) -> Vec<crate::platform::EmbeddedViewPlacement> {
        self.scale_embedded_views(self.inner.composited_embedded_views())
    }

    fn embedded_view_placements(&self, scale: f64) -> Vec<crate::platform::EmbeddedViewPlacement> {
        self.scale_embedded_views(self.inner.embedded_view_placements(scale * self.zoom))
    }
    fn base_color(&self) -> peniko::Color {
        self.inner.base_color()
    }
    fn inhibit_display_idle(&self) -> bool {
        self.inner.inhibit_display_idle()
    }
    fn has_anim(&self) -> bool {
        self.inner.has_anim() || self.zoom != self.controller.factor()
    }
    fn animation_deadline(&self) -> Option<web_time::Instant> {
        self.inner.animation_deadline()
    }
    fn set_wake_callback(&mut self, w: crate::WakeCallback) {
        *self.controller.0.wake.lock().unwrap() = Some(w.clone());
        self.inner.set_wake_callback(w)
    }
    fn poll_async(&mut self) -> bool {
        self.inner.poll_async() || self.zoom != self.controller.factor()
    }
    fn pointer_cursor(&self) -> crate::style::CursorStyle {
        self.inner.pointer_cursor()
    }
    fn set_semantics_enabled(&mut self, e: bool) {
        self.inner.set_semantics_enabled(e)
    }
    fn take_accessibility_announcements(&mut self) -> Vec<String> {
        self.inner.take_accessibility_announcements()
    }
    fn semantic_snapshot(&self) -> Option<Arc<SemanticSnapshot>> {
        let snapshot = self.inner.semantic_snapshot()?;
        if self.zoom == 1. {
            return Some(snapshot);
        }
        let mut snapshot = (*snapshot).clone();
        for node in &mut snapshot.nodes {
            for n in &mut node.bounds {
                *n *= self.zoom as f32;
            }
        }
        for text in snapshot
            .input_text
            .values_mut()
            .chain(snapshot.hosted_text.iter_mut().map(|(_, text)| text))
        {
            text.origin = text.origin.map(|position| position * self.zoom as f32);
            text.scale *= self.zoom as f32;
        }
        Some(Arc::new(snapshot))
    }

    fn embedded_view_for_semantic_focus(&self, target: u64) -> Option<plico::EmbeddedViewKey> {
        self.inner.embedded_view_for_semantic_focus(target)
    }
    fn handle_semantic_action(&mut self, a: crate::SemanticAction) -> bool {
        self.inner.handle_semantic_action(a)
    }
    fn handle_event(&mut self, mut event: UiEvent) -> EventResponse {
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && (key.modifiers.control() || (cfg!(target_os = "macos") && key.modifiers.meta()))
        {
            let command = match key.key.as_str() {
                "+" | "=" => Some((self.controller.factor() + 0.25).min(3.)),
                "-" | "_" => Some((self.controller.factor() - 0.25).max(0.5)),
                "0" => Some(1.),
                _ => None,
            };
            if let Some(command) = command {
                self.controller.set(command);
                return EventResponse {
                    handled: true,
                    request_redraw: true,
                    ..Default::default()
                };
            }
        }
        match &mut event {
            UiEvent::NativeDrag(
                plico::NativeDragEvent::Hover(offer) | plico::NativeDragEvent::RequestDrop(offer),
            ) => {
                if let Some([x, y]) = &mut offer.position {
                    *x /= self.zoom;
                    *y /= self.zoom;
                }
            }
            UiEvent::Pointer(p) => {
                p.position.x /= self.zoom;
                p.position.y /= self.zoom;
            }
            UiEvent::Gesture(gesture) => {
                gesture.map_position(|point| crate::Point {
                    x: point.x / self.zoom,
                    y: point.y / self.zoom,
                });
                if let GestureEvent::Pan {
                    delta_x, delta_y, ..
                } = gesture
                {
                    *delta_x /= self.zoom;
                    *delta_y /= self.zoom;
                }
            }
            UiEvent::Wheel(w) => {
                w.position.x /= self.zoom;
                w.position.y /= self.zoom;
                w.delta_x /= self.zoom;
                w.delta_y /= self.zoom;
            }
            UiEvent::WindowMetrics(m) => {
                self.window_metrics = Some(*m);
                *m = self.zoomed_metrics(*m);
            }
            _ => {}
        }
        let mut response = self.inner.handle_event(event);
        if let Some(request) = &mut response.start_native_drag {
            self.scale_drag_preview(request);
        }
        response
    }
    fn ime_state(&self) -> Option<crate::ImeState> {
        let mut state = self.inner.ime_state()?;
        for x in &mut state.cursor_area {
            *x *= self.zoom;
        }
        Some(state)
    }
    fn ime_text_for_range(&self, range: std::ops::Range<usize>) -> Option<String> {
        self.ime_query_text(range).map(|result| result.value)
    }
    fn ime_bounds_for_range(&self, range: std::ops::Range<usize>) -> Option<[f64; 4]> {
        self.ime_query_bounds(range).map(|result| result.value)
    }
    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        self.inner.ime_query_text(range)
    }
    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        self.inner
            .ime_query_bounds(range)
            .map(|result| result.map(|rect| rect.map(|v| v * self.zoom)))
    }
    fn ime_character_index_for_point(&self, point: crate::Point) -> Option<usize> {
        self.inner.ime_character_index_for_point(crate::Point {
            x: point.x / self.zoom,
            y: point.y / self.zoom,
        })
    }
    fn take_native_drag(&mut self) -> Option<crate::NativeDragRequest> {
        let mut request = self.inner.take_native_drag()?;
        self.scale_drag_preview(&mut request);
        Some(request)
    }

    fn take_effect(&mut self) -> Option<crate::EffectRequest> {
        let mut request = self.inner.take_effect()?;
        if let crate::platform::EffectPayload::ContextMenuShow(menu) = &mut request.payload
            && let Some(position) = &mut menu.position
        {
            position.x = (f64::from(position.x) * self.zoom).round() as i32;
            position.y = (f64::from(position.y) * self.zoom).round() as i32;
        }
        Some(request)
    }
    fn complete_effect(&mut self, e: crate::EffectCompletion) {
        self.inner.complete_effect(e)
    }
    fn close_requested(&mut self) -> bool {
        self.inner.close_requested()
    }
    fn set_presentation_lead(&mut self, lead: std::time::Duration) {
        self.inner.set_presentation_lead(lead);
    }
    fn wants_display_refresh_rate(&self) -> bool {
        self.inner.wants_display_refresh_rate()
    }
    fn push_frame_stats(&mut self, s: &crate::FrameStats) {
        self.inner.push_frame_stats(s)
    }
    fn augment_frame_stats(&self, s: &mut crate::FrameStats) {
        self.inner.augment_frame_stats(s)
    }
    fn take_screenshot_request(&mut self) -> Option<crate::ScreenshotRequest> {
        self.inner.take_screenshot_request()
    }
    fn complete_screenshot(
        &mut self,
        path: &std::path::Path,
        result: Result<std::path::PathBuf, String>,
    ) {
        self.inner.complete_screenshot(path, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    #[test]
    fn pinch_and_pan_reach_the_zoomed_view_in_content_units() {
        use crate::GesturePhase;
        struct Receiver(std::rc::Rc<std::cell::Cell<Option<GestureEvent>>>);
        impl FrameSource for Receiver {
            fn base_color(&self) -> peniko::Color {
                peniko::Color::BLACK
            }
            fn handle_event(&mut self, event: UiEvent) -> EventResponse {
                if let UiEvent::Gesture(gesture) = event {
                    self.0.set(Some(gesture));
                }
                EventResponse::IGNORED
            }
        }

        let seen = std::rc::Rc::new(std::cell::Cell::new(None));
        let mut zoom = ZoomSource::new(Box::new(Receiver(seen.clone())));
        zoom.controller().set(1.5);
        zoom.prepare_layout(&mut TextContext::new(), 300, 180)
            .unwrap();
        let pinch = |position| GestureEvent::Pinch {
            position,
            delta: 0.75,
            phase: GesturePhase::Changed,
        };
        let pan = |position, delta_x, delta_y| GestureEvent::Pan {
            position,
            delta_x,
            delta_y,
            phase: GesturePhase::Changed,
        };
        let hold = |position| GestureEvent::Hold {
            position,
            fingers: Some(3),
            phase: GesturePhase::Started,
        };
        for (input, expected) in [
            (
                pinch(Some(Point { x: 240., y: 90. })),
                pinch(Some(Point { x: 160., y: 60. })),
            ),
            (pinch(None), pinch(None)),
            (
                pan(Some(Point { x: 240., y: 90. }), -15., 6.),
                pan(Some(Point { x: 160., y: 60. }), -10., 4.),
            ),
            (
                hold(Some(Point { x: 240., y: 90. })),
                hold(Some(Point { x: 160., y: 60. })),
            ),
        ] {
            zoom.handle_event(UiEvent::Gesture(input));
            assert_eq!(seen.take(), Some(expected));
        }
    }
    #[test]
    fn click_distance_stays_in_window_units_when_zoom_or_host_settings_change() {
        use crate::MultiClickSettings;
        struct Capture(Arc<std::sync::Mutex<Vec<MultiClickSettings>>>);
        impl FrameSource for Capture {
            fn base_color(&self) -> peniko::Color {
                peniko::Color::BLACK
            }
            fn set_multi_click_settings(&mut self, settings: MultiClickSettings) {
                self.0.lock().unwrap().push(settings);
            }
        }
        let received = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut zoom = ZoomSource::new(Box::new(Capture(received.clone())));
        let controller = zoom.controller();
        controller.set(2.);
        zoom.set_multi_click_settings(MultiClickSettings {
            interval: std::time::Duration::from_millis(750),
            distance: 6.,
        });
        let first = *received.lock().unwrap().last().unwrap();
        assert_eq!(first.distance, 3.);
        assert_eq!(first.interval, std::time::Duration::from_millis(750));
        controller.set(1.5);
        zoom.prepare_layout(&mut TextContext::new(), 300, 200)
            .unwrap();
        assert_eq!(received.lock().unwrap().last().unwrap().distance, 4.);
        zoom.set_multi_click_settings(MultiClickSettings {
            distance: f64::NAN,
            ..Default::default()
        });
        assert_eq!(received.lock().unwrap().last().unwrap().distance, 4. / 1.5);
    }
}
