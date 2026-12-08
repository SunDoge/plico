//! Retained animated-image surface. IO and decoding remain in the host worker.
use crate::{
    PaintContext, WakeCallback, Widget, WidgetChanges,
    animated_image::{AnimatedImage, ImagePlayer},
};
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico::widgets::{IMAGE_FADE_DURATION, image_fade_opacity};
use plico::{Clock, SystemClock};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use web_time::Instant;
/// Serializable UI state need not contain decoded pixels or player handles.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageLoadStatus {
    /// No request yet.
    Idle,
    /// A host request is in progress.
    Loading,
    /// Decoded frames ready for playback.
    Ready {
        /// Full canvas pixel dimensions.
        size: [f32; 2],
        /// Cached frame count.
        frames: usize,
        /// Retained decoded RGBA bytes.
        bytes: u64,
    },
    /// Download/decoding failed; the host may retry.
    Failed(String),
}
struct Shared {
    image: Option<Arc<AnimatedImage>>,
    status: ImageLoadStatus,
    generation: u64,
    clock: Arc<dyn Clock>,
    fade_until: Option<Duration>,
    paused: bool,
    restart: u64,
    revision: u64,
    wake: WakeCallback,
}
/// Thread-safe host resource handle. Completions use generation tickets so an
/// older download cannot overwrite a newer selection.
#[derive(Clone)]
pub struct ImageSurfaceState(Arc<Mutex<Shared>>);
impl std::fmt::Debug for ImageSurfaceState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ImageSurfaceState")
            .field(&self.status())
            .finish()
    }
}
impl PartialEq for ImageSurfaceState {
    /// Observable surface state, not allocation identity: two hosts holding
    /// the same status compare equal, so a serialized app state restored
    /// into a fresh surface still matches the live one. A poisoned lock
    /// compares unequal rather than panicking.
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.0, &other.0) {
            return !self.0.is_poisoned();
        }
        // Capture the left state before locking the right. Concurrent a == b
        // and b == a comparisons must never wait on each other's mutex.
        let (status, paused, revision, image) = {
            let Ok(a) = self.0.lock() else { return false };
            (a.status.clone(), a.paused, a.revision, a.image.clone())
        };
        let Ok(b) = other.0.lock() else { return false };
        status == b.status
            && paused == b.paused
            && revision == b.revision
            && image.as_ref().map(Arc::as_ptr) == b.image.as_ref().map(Arc::as_ptr)
    }
}
impl Default for ImageSurfaceState {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Shared {
            image: None,
            status: ImageLoadStatus::Idle,
            generation: 0,
            clock: Arc::new(SystemClock::default()),
            fade_until: None,
            paused: false,
            restart: 0,
            revision: 0,
            wake: Arc::new(|| {}),
        })))
    }
}
impl ImageSurfaceState {
    fn update<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        let (result, wake) = {
            let mut shared = self.0.lock().unwrap();
            {
                let result = f(&mut shared);
                shared.revision += 1;
                (result, shared.wake.clone())
            }
        };
        wake();
        result
    }
    /// Start a request and clear the previous resource; returns its completion ticket.
    pub fn begin_loading(&self) -> u64 {
        self.update(|s| {
            s.generation += 1;
            s.image = None;
            s.fade_until = None;
            s.status = ImageLoadStatus::Loading;
            s.paused = false;
            s.generation
        })
    }
    /// Publish a decoded resource or error. Returns false for an obsolete completion.
    pub fn complete(&self, ticket: u64, result: Result<Arc<AnimatedImage>, String>) -> bool {
        self.complete_with_fade(ticket, result, false)
    }

    /// Publish an arrival with an optional 180 ms linear fade on the surface clock.
    pub fn complete_with_fade(
        &self,
        ticket: u64,
        result: Result<Arc<AnimatedImage>, String>,
        fade: bool,
    ) -> bool {
        self.finish_loading(ticket, |s| {
            s.fade_until =
                (fade && result.is_ok()).then(|| s.clock.now().saturating_add(IMAGE_FADE_DURATION));
            match result {
                Ok(image) => {
                    s.status = ImageLoadStatus::Ready {
                        size: image.size(),
                        frames: image.frame_count(),
                        bytes: image.byte_len(),
                    };
                    s.image = Some(image);
                }
                Err(error) => {
                    s.status = ImageLoadStatus::Failed(error);
                    s.image = None;
                }
            }
        })
    }

    /// Discard an unstarted load so it can be requested again when visible.
    pub fn abandon(&self, ticket: u64) -> bool {
        self.finish_loading(ticket, |s| s.status = ImageLoadStatus::Idle)
    }

    fn finish_loading(&self, ticket: u64, finish: impl FnOnce(&mut Shared)) -> bool {
        let wake = {
            let mut shared = self.0.lock().unwrap();
            if shared.generation != ticket || shared.status != ImageLoadStatus::Loading {
                return false;
            }
            finish(&mut shared);
            shared.revision += 1;
            shared.wake.clone()
        };
        wake();
        true
    }
    /// Replace the callback that wakes the host after resource or playback changes.
    pub fn set_wake_callback(&self, wake: WakeCallback) {
        self.0.lock().unwrap().wake = wake;
    }

    /// Revision of the image, loading status, or playback controls.
    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }

    /// Test whether two handles refer to the same live resource.
    pub fn same_source(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Current loading metadata (never clones the pixels).
    pub fn status(&self) -> ImageLoadStatus {
        self.0.lock().unwrap().status.clone()
    }
    /// Whether playback is explicitly paused.
    pub fn paused(&self) -> bool {
        self.0.lock().unwrap().paused
    }
    /// Pause/resume on the next host paint; no request to repaint continuously.
    pub fn set_paused(&self, paused: bool) {
        self.update(|s| s.paused = paused);
    }
    /// Restart from frame zero and resume playback.
    pub fn restart(&self) {
        self.update(|s| {
            s.restart += 1;
            s.paused = false;
        });
    }
}
/// Framework widget hosting full-resolution cached frames in a contain-fit slot.
/// Requests only the next frame deadline; hidden, paused and finished images idle.
pub struct ImageSurface {
    state: ImageSurfaceState,
    clock: Arc<dyn Clock>,
    image: Option<Arc<AnimatedImage>>,
    player: Option<ImagePlayer>,
    paused: bool,
    restart: u64,
    revision: u64,
    visible: bool,
    generation: u64,
    fade_until: Option<Duration>,
    deadline: Option<Instant>,
}
impl ImageSurface {
    /// Use a monotonic system clock at the host boundary.
    pub fn new(state: ImageSurfaceState) -> Self {
        let clock = state.0.lock().unwrap().clock.clone();
        Self::with_clock(state, clock)
    }
    /// Inject a clock, including VirtualClock for deterministic tests.
    pub fn with_clock(state: ImageSurfaceState, clock: Arc<dyn Clock>) -> Self {
        {
            let mut shared = state.0.lock().unwrap();
            if !Arc::ptr_eq(&shared.clock, &clock) {
                shared.fade_until = shared.fade_until.map(|until| {
                    clock
                        .now()
                        .saturating_add(until.saturating_sub(shared.clock.now()))
                });
                shared.clock = clock.clone();
            }
        }
        Self {
            state,
            clock,
            image: None,
            player: None,
            paused: false,
            restart: 0,
            revision: 0,
            visible: false,
            generation: 0,
            fade_until: None,
            deadline: None,
        }
    }
    fn synchronize(&mut self, now: Duration) -> WidgetChanges {
        let shared = self.state.0.lock().unwrap();
        let replaced = self.generation != shared.generation
            || match (&self.image, &shared.image) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            };
        let changed = self.revision != shared.revision
            || replaced
            || self.paused != shared.paused
            || self.restart != shared.restart;
        if replaced {
            self.generation = shared.generation;
            self.image = shared.image.clone();
            self.player = self.image.clone().map(ImagePlayer::new);
            self.fade_until = shared
                .fade_until
                .map(|until| now.saturating_add(until.saturating_sub(shared.clock.now())));
        }
        if let Some(player) = self.player.as_mut() {
            if self.restart != shared.restart {
                player.restart(now);
            }
            if shared.paused {
                player.pause(now);
            } else {
                player.play(now);
            }
        }
        self.paused = shared.paused;
        self.restart = shared.restart;
        self.revision = shared.revision;
        if changed {
            self.deadline = None;
            WidgetChanges::REDRAW
        } else {
            WidgetChanges::empty()
        }
    }

    /// Paint on the host frame clock and return the delay until another paint is needed.
    /// Zero requests the next display frame during the arrival fade.
    pub fn paint_at(
        &mut self,
        scene: &mut crate::Scene,
        rect: Rect,
        now: Duration,
        skip_fade: bool,
    ) -> Option<Duration> {
        self.synchronize(now);
        if rect.is_zero_area() {
            return None;
        }
        let sample = self.player.as_mut()?.sample(now);
        let opacity = if skip_fade {
            1.
        } else {
            self.fade_until.map_or(1., |until| {
                image_fade_opacity(IMAGE_FADE_DURATION.saturating_sub(until.saturating_sub(now)))
            })
        };
        let next = if opacity < 1. {
            Some(Duration::ZERO)
        } else {
            sample.next_frame_after
        };
        let (width, height) = (rect.width() as f32, rect.height() as f32);
        for y in 0..(height / 20.).ceil() as u32 {
            for x in 0..(width / 20.).ceil() as u32 {
                let shade = if (x + y) % 2 == 0 { 224 } else { 242 };
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(shade, shade, shade),
                    None,
                    &Rect::new(
                        rect.x0 + f64::from(x * 20),
                        rect.y0 + f64::from(y * 20),
                        (rect.x0 + f64::from((x + 1) * 20)).min(rect.x1),
                        (rect.y0 + f64::from((y + 1) * 20)).min(rect.y1),
                    ),
                );
            }
        }
        let [iw, ih] = sample.image.size();
        let scale = (width / iw).min(height / ih);
        let transform = Affine::translate((
            rect.x0 + f64::from((width - iw * scale) / 2.),
            rect.y0 + f64::from((height - ih * scale) / 2.),
        )) * Affine::scale(scale as f64);
        let brush = peniko::ImageBrushRef::from(sample.image.brush()).multiply_alpha(opacity);
        scene.draw_image(brush, transform);
        next
    }
}

impl Widget for ImageSurface {
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.state.set_wake_callback(wake);
    }
    fn poll_async_changes(&mut self) -> WidgetChanges {
        self.synchronize(self.clock.now())
    }
    fn visibility_changed(&mut self, visible: bool) -> WidgetChanges {
        self.visible = visible;
        if !visible {
            self.deadline = None;
        }
        WidgetChanges::REDRAW
    }
    fn animation_deadline(&self) -> Option<Instant> {
        if self.visible { self.deadline } else { None }
    }
    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        let [width, height] = cx.size();
        let rect = Rect::new(0., 0., f64::from(width), f64::from(height));
        self.deadline = self
            .paint_at(cx.scene_mut(), rect, self.clock.now(), false)
            .and_then(|delay| Instant::now().checked_add(delay));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn resource() -> Arc<AnimatedImage> {
        Arc::new(
            AnimatedImage::decode_gif(
                &crate::animated_image::gif_tests::fixture(Some(
                    image::codecs::gif::Repeat::Infinite,
                )),
                crate::animated_image::AnimationLimits::default(),
            )
            .unwrap(),
        )
    }
    fn paint(widget: &mut ImageSurface, text: &mut crate::TextContext) -> crate::Scene {
        let mut context = PaintContext::new(100., 100., 1., text);
        widget.paint(&mut context);
        context.finish()
    }
    #[test]
    fn playback_uses_injected_time_and_stale_loads_cannot_replace_newer_resources() {
        let state = ImageSurfaceState::default();
        let stale = state.begin_loading();
        let current = state.begin_loading();
        assert!(!state.complete(stale, Err("old failure".into())));
        assert_eq!(state.status(), ImageLoadStatus::Loading);
        assert!(state.complete(current, Ok(resource())));
        let clock = plico::VirtualClock::default();
        let mut widget = ImageSurface::with_clock(state.clone(), Arc::new(clock.clone()));
        widget.visibility_changed(true);
        let mut text = crate::TextContext::new();
        let first = paint(&mut widget, &mut text);
        assert!(widget.animation_deadline().is_some());
        clock.advance(Duration::from_millis(100)).unwrap();
        let second = paint(&mut widget, &mut text);
        // The frame handles have different pixel identity, not newly encoded PNGs.
        let sample = widget.player.as_mut().unwrap().sample(clock.now());
        assert_eq!(sample.index, 1);
        assert!(!first.commands.is_empty() && !second.commands.is_empty());
        state.set_paused(true);
        paint(&mut widget, &mut text);
        clock.advance(Duration::from_secs(1)).unwrap();
        paint(&mut widget, &mut text);
        assert_eq!(widget.player.as_mut().unwrap().sample(clock.now()).index, 1);
        assert!(widget.animation_deadline().is_none());
        state.restart();
        paint(&mut widget, &mut text);
        assert_eq!(widget.player.as_mut().unwrap().sample(clock.now()).index, 0);
        widget.visibility_changed(false);
        assert!(widget.animation_deadline().is_none());
    }
    #[test]
    fn arrivals_fade_on_the_surface_clock_and_abandoned_tickets_stay_invalid() {
        let state = ImageSurfaceState::default();
        let clock = plico::VirtualClock::default();
        let mut widget = ImageSurface::with_clock(state.clone(), Arc::new(clock.clone()));
        widget.visibility_changed(true);
        let discarded = state.begin_loading();
        assert!(state.abandon(discarded));
        assert_eq!(state.status(), ImageLoadStatus::Idle);
        assert!(!state.complete_with_fade(discarded, Ok(resource()), true));
        let mut text = crate::TextContext::new();
        let mut alpha = |widget: &mut ImageSurface| {
            let scene = paint(widget, &mut text);
            let Some(crate::PaintCommand::Fill {
                brush: peniko::Brush::Image(image),
                ..
            }) = scene.commands.last()
            else {
                panic!("expected an image after the checkerboard");
            };
            image.sampler.alpha
        };
        let ticket = state.begin_loading();
        assert!(state.complete_with_fade(ticket, Ok(resource()), true));
        state.set_paused(true);
        // Time since delivery counts even before the first paint.
        clock.advance(Duration::from_millis(90)).unwrap();
        assert_eq!(alpha(&mut widget), 0.5);
        assert!(widget.animation_deadline().is_some());
        clock.advance(Duration::from_millis(90)).unwrap();
        assert_eq!(alpha(&mut widget), 1.);
        assert!(widget.animation_deadline().is_none());
        let ticket = state.begin_loading();
        assert!(state.complete_with_fade(ticket, Ok(resource()), false));
        assert!(!state.abandon(ticket));
        assert_eq!(alpha(&mut widget), 1.);
    }

    #[test]
    fn failure_also_requests_redraw_when_no_image_was_loaded() {
        let state = ImageSurfaceState::default();
        let mut widget = ImageSurface::new(state.clone());
        let ticket = state.begin_loading();
        widget.poll_async_changes();
        state.complete(ticket, Err("offline".into()));
        assert!(widget.poll_async_changes().contains(WidgetChanges::REDRAW));
    }
}
