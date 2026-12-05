use plico_desktop::{EffectRequest, HostView, Source};
use plico_renderer::{
    EventResponse, FrameSource, FrameSourceError, Scene, TextContext, UiEvent, layout::PlacedNode,
};
use std::time::{Duration, Instant};

// Keep benchmark runs at the same 60 Hz deadline, including uncapped Xvfb surfaces.
pub struct Paced<V: HostView> {
    source: Source<V>,
    next: Instant,
    active: bool,
}

impl<V: HostView> Paced<V> {
    pub fn new(view: V, active: bool) -> Self {
        Self {
            source: Source::new(view),
            next: Instant::now(),
            active,
        }
    }
}

impl<V: HostView> FrameSource for Paced<V> {
    fn build_frame(&mut self, text: &mut TextContext, width: u32, height: u32) -> Vec<PlacedNode> {
        self.source.build_frame(text, width, height)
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
