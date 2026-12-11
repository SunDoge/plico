use plico_desktop::EffectRequest;
use plico_renderer::{EventResponse, FrameSource, FrameSourceError, Scene, TextContext, UiEvent};
use std::time::{Duration, Instant};

// Keep benchmark runs at the same 60 Hz deadline, including uncapped Xvfb surfaces.
pub struct Paced<S: FrameSource> {
    source: S,
    next: Instant,
    active: bool,
}

impl<S: FrameSource> Paced<S> {
    pub fn new(source: S, active: bool) -> Self {
        Self {
            source,
            next: Instant::now(),
            active,
        }
    }
}

impl<S: FrameSource> FrameSource for Paced<S> {
    fn prepare_layout(
        &mut self,
        text: &mut TextContext,
        width: u32,
        height: u32,
    ) -> Result<(), FrameSourceError> {
        self.source.prepare_layout(text, width, height)
    }

    fn render_frame(
        &mut self,
        scene: &mut Scene,
        text: &mut TextContext,
        size: (u32, u32),
        scale: f64,
    ) -> Result<(usize, f64, f64), FrameSourceError> {
        let result = FrameSource::render_frame(&mut self.source, scene, text, size, scale);
        self.next = Instant::now() + Duration::from_secs_f64(1. / 60.);
        result
    }

    fn base_color(&self) -> peniko::Color {
        self.source.base_color()
    }

    fn prepare_for_event(&mut self, text: &mut TextContext) -> Result<(), FrameSourceError> {
        self.source.prepare_for_event(text)
    }

    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        self.source.handle_event(event)
    }

    fn animation_deadline(&self) -> Option<Instant> {
        self.active.then_some(self.next)
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.source.take_effect()
    }
}
