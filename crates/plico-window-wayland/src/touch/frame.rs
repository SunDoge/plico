//! Touch frame buffering follows SCTK 0.21.1's TouchData (MIT).
//! See licenses/SCTK-MIT.txt. Keep geometry together with the position even
//! when the compositor sends shape and orientation after motion.
use plico_renderer::TouchGeometry;
use wayland_client::protocol::wl_touch::Event;

#[derive(Default)]
pub(super) struct Frame {
    active: Vec<i32>,
    pending: Pending,
}

#[derive(Default)]
pub(super) struct Pending {
    pub events: Vec<(usize, Event)>,
    pub samples: Vec<Sample>,
}

#[derive(Default)]
pub(super) struct Sample {
    id: i32,
    ended: bool,
    pub positioned: bool,
    pub geometry: TouchGeometry,
}

impl Frame {
    pub fn queue(&mut self, event: Event) -> bool {
        let id = match &event {
            Event::Down { id, .. }
            | Event::Up { id, .. }
            | Event::Motion { id, .. }
            | Event::Shape { id, .. }
            | Event::Orientation { id, .. } => *id,
            Event::Frame => return true,
            _ => return false,
        };
        if matches!(event, Event::Down { .. }) {
            self.active.push(id);
        }
        let ended = matches!(event, Event::Up { .. });
        if ended {
            self.active.retain(|active| *active != id);
        }

        let index = self
            .pending
            .samples
            .iter()
            .rposition(|s| s.id == id && !s.ended)
            .unwrap_or_else(|| {
                let index = self.pending.samples.len();
                self.pending.samples.push(Sample {
                    id,
                    ..Default::default()
                });
                index
            });
        let sample = &mut self.pending.samples[index];
        match event {
            Event::Shape { major, minor, .. } => {
                sample.geometry.diameters = Some([major as f32, minor as f32]);
            }
            Event::Orientation { orientation, .. } => {
                sample.geometry.orientation = Some(orientation as f32);
            }
            _ => sample.positioned = true,
        }
        sample.ended = ended;
        self.pending.events.push((index, event));
        // Some Weston versions omit frame after the final finger lifts.
        ended && self.active.is_empty()
    }

    pub fn take_pending(&mut self) -> Pending {
        std::mem::take(&mut self.pending)
    }

    pub fn recycle(&mut self, mut pending: Pending) {
        pending.samples.clear();
        self.pending = pending;
    }

    pub fn cancel(&mut self) {
        self.active.clear();
        self.pending.events.clear();
        self.pending.samples.clear();
    }
}
