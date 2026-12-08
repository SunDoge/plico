//! Bounded intrinsic probes, separate from the assigned layout geometry.

use crate::{BoxConstraints, Size};

#[derive(Clone, Copy)]
struct Probe {
    constraints: [u32; 4],
    result: LayoutMeasurement,
}

#[derive(Clone, Copy)]
pub(crate) struct LayoutMeasurement {
    pub(crate) size: Size,
    pub(crate) baselines: [Option<f32>; 2],
}

#[derive(Default)]
pub(crate) struct LayoutMeasurements {
    entries: [Option<Probe>; 4],
    next: usize,
}

impl LayoutMeasurements {
    pub(crate) fn get(&self, constraints: BoxConstraints) -> Option<LayoutMeasurement> {
        let constraints = key(constraints);
        self.entries
            .iter()
            .flatten()
            .find(|entry| entry.constraints == constraints)
            .map(|entry| entry.result)
    }

    pub(crate) fn insert(&mut self, constraints: BoxConstraints, result: LayoutMeasurement) {
        self.entries[self.next] = Some(Probe {
            constraints: key(constraints),
            result,
        });
        self.next = (self.next + 1) % self.entries.len();
    }
}

fn key(constraints: BoxConstraints) -> [u32; 4] {
    [
        constraints.min.width,
        constraints.min.height,
        constraints.max.width,
        constraints.max.height,
    ]
    .map(f32::to_bits)
}
