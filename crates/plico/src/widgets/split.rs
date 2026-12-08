//! Split geometry and input follow MyGO ui/split.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).

/// Which dimension the divider moves along.
#[doc(hidden)]
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

impl SplitAxis {
    pub fn step(self, metrics: crate::Metrics) -> f64 {
        f64::from(metrics.spacing) * 2.5
    }
}

/// Optional logical-pixel bounds for the leading/top and trailing/bottom panes.
/// Zero leaves a bound unspecified.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SplitLimits {
    pub first_min: f32,
    pub first_max: f32,
    pub second_min: f32,
    pub second_max: f32,
}

#[derive(Clone, Copy)]
struct PaneBounds {
    min: f32,
    max: f32,
}

impl PaneBounds {
    fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max: if max > 0. {
                max.max(min)
            } else {
                f32::INFINITY
            },
        }
    }
}

/// Shared split geometry for retained and immediate widget front ends.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct SplitGeometry {
    pub lengths: [f32; 2],
    pub minimum: f32,
    pub maximum: f32,
    bounds: [PaneBounds; 2],
    room: f32,
    percent: bool,
    sized_second: bool,
    min_pane: f32,
}

impl SplitLimits {
    #[doc(hidden)]
    pub fn geometry(
        self,
        room: f32,
        value: f32,
        percent: bool,
        sized_second: bool,
        min_pane: f32,
    ) -> SplitGeometry {
        let limits = self;
        let requested = if percent {
            nonnegative(value).min(100.) * room / 100.
        } else {
            nonnegative(value)
        };
        // Unconstrained pixel splits may author a narrower sized pane.
        let sized_min = if !percent && limits == SplitLimits::default() {
            requested.min(min_pane)
        } else {
            min_pane
        };
        let bounds = [
            PaneBounds::new(
                limits
                    .first_min
                    .max(if sized_second { min_pane } else { sized_min }),
                limits.first_max,
            ),
            PaneBounds::new(
                limits
                    .second_min
                    .max(if sized_second { sized_min } else { min_pane }),
                limits.second_max,
            ),
        ];
        let lengths = pane_lengths(room, requested, sized_second, bounds);
        let movement_minimum = bounds.map(|bound| bound.min.max(min_pane));
        let minimum = movement_minimum[0]
            .max(room - bounds[1].max)
            .min(bounds[0].max);
        let maximum = (room - movement_minimum[1]).min(bounds[0].max).max(minimum);
        SplitGeometry {
            lengths,
            minimum,
            maximum,
            bounds,
            room,
            percent,
            sized_second,
            min_pane,
        }
    }
}

impl SplitGeometry {
    #[doc(hidden)]
    pub fn binding(self, position: f32) -> Option<f32> {
        if self.percent && self.room <= 0. {
            return None;
        }
        let leading = position.clamp(self.minimum, self.maximum);
        let chosen = if self.sized_second {
            self.room - leading
        } else {
            leading
        };
        Some(if self.percent {
            (chosen * 100. / self.room).clamp(0., 100.)
        } else {
            chosen.max(0.)
        })
    }

    #[doc(hidden)]
    pub fn reset(self, value: f32) -> f32 {
        if self.percent {
            nonnegative(value).min(100.)
        } else {
            let bound = self.bounds[usize::from(self.sized_second)];
            nonnegative(value).clamp(bound.min.max(self.min_pane), bound.max.max(self.min_pane))
        }
    }
}

fn nonnegative(value: f32) -> f32 {
    if value.is_finite() { value.max(0.) } else { 0. }
}
fn pane_lengths(
    room: f32,
    requested: f32,
    sized_second: bool,
    bounds: [PaneBounds; 2],
) -> [f32; 2] {
    let index = usize::from(sized_second);
    let [sized, rest] = [bounds[index], bounds[1 - index]];
    let lower = sized.min.max(room - rest.max).min(sized.max);
    let upper = (room - rest.min).min(sized.max).max(sized.min);
    let fixed = requested.clamp(lower.min(upper), upper);
    let remainder = (room - fixed).clamp(rest.min, rest.max);
    if sized_second {
        [remainder, fixed]
    } else {
        [fixed, remainder]
    }
}
