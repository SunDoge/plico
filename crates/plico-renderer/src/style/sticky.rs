use std::sync::Arc;

/// Retained nonnegative insets for scroll-linked sticky positioning.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StickyInsets(Option<Arc<StickyEdges>>);

#[derive(Clone, Debug, Default, PartialEq)]
struct StickyEdges {
    percent: plico::StickyPercent,
    top: Option<f32>,
    bottom: Option<f32>,
    inline_start: Option<f32>,
    inline_end: Option<f32>,
}

impl StickyInsets {
    /// Create insets for the top and logical leading edges.
    pub fn new(top: Option<f32>, inline_start: Option<f32>) -> Self {
        Self::from_edges(top, None, inline_start)
    }

    /// Create constraints for a flow child. Ordinary nodes need no storage.
    pub fn from_edges(top: Option<f32>, bottom: Option<f32>, inline_start: Option<f32>) -> Self {
        Self::logical_edges(top, bottom, inline_start, None)
    }

    /// Constrain any combination of vertical and logical horizontal edges.
    pub fn logical_edges(
        top: Option<f32>,
        bottom: Option<f32>,
        inline_start: Option<f32>,
        inline_end: Option<f32>,
    ) -> Self {
        Self::with_units(top, bottom, inline_start, inline_end, Default::default())
    }

    /// Retain authored units until the scrollport is known during placement.
    pub fn with_units(
        top: Option<f32>,
        bottom: Option<f32>,
        inline_start: Option<f32>,
        inline_end: Option<f32>,
        percent: plico::StickyPercent,
    ) -> Self {
        let valid = |value: Option<f32>| value.filter(|v| *v >= 0.);
        let edges = StickyEdges {
            percent,
            top: valid(top),
            bottom: valid(bottom),
            inline_start: valid(inline_start),
            inline_end: valid(inline_end),
        };
        Self((edges != StickyEdges::default()).then(|| Arc::new(edges)))
    }

    /// Top edge, if constrained.
    pub fn top(&self) -> Option<f32> {
        self.0.as_ref()?.top
    }

    /// Bottom edge, if constrained.
    pub fn bottom(&self) -> Option<f32> {
        self.0.as_ref()?.bottom
    }

    /// Whether vertical placement is constrained.
    pub fn vertical(&self) -> bool {
        self.top().is_some() || self.bottom().is_some()
    }

    /// Leading inline edge, if constrained.
    pub fn inline_start(&self) -> Option<f32> {
        self.0.as_ref()?.inline_start
    }

    /// Trailing inline edge, if constrained.
    pub fn inline_end(&self) -> Option<f32> {
        self.0.as_ref()?.inline_end
    }

    /// Whether horizontal placement is constrained.
    pub fn horizontal(&self) -> bool {
        self.inline_start().is_some() || self.inline_end().is_some()
    }

    /// Resolve top and bottom to logical pixels using the vertical padding box.
    pub fn resolve_vertical(&self, height: f32) -> [Option<f32>; 2] {
        let Some(e) = self.0.as_ref() else {
            return [None; 2];
        };
        [
            resolve(e.top, e.percent.top, height),
            resolve(e.bottom, e.percent.bottom, height),
        ]
    }

    /// Resolve logical start and end using the horizontal padding box.
    pub fn resolve_horizontal(&self, width: f32) -> [Option<f32>; 2] {
        let Some(e) = self.0.as_ref() else {
            return [None; 2];
        };
        [
            resolve(e.inline_start, e.percent.inline_start, width),
            resolve(e.inline_end, e.percent.inline_end, width),
        ]
    }

    /// Border-box displacement along the block axis in window-logical pixels.
    pub fn vertical_shift(
        &self,
        bounds: [f32; 2],
        margins: [f32; 2],
        parent: [f32; 2],
        port: [f32; 2],
    ) -> f32 {
        let insets = self.resolve_vertical(port[1] - port[0]);
        sticky_shift(bounds, margins, parent, port, insets, false)
    }

    /// Border-box displacement along the inline axis. Coordinates and margins
    /// are physical left/right pairs; the leading constraint wins in either direction.
    pub fn horizontal_shift(
        &self,
        bounds: [f32; 2],
        margins: [f32; 2],
        parent: [f32; 2],
        port: [f32; 2],
        rtl: bool,
    ) -> f32 {
        let [start, end] = self.resolve_horizontal(port[1] - port[0]);
        let insets = if rtl { [end, start] } else { [start, end] };
        sticky_shift(bounds, margins, parent, port, insets, rtl)
    }
}

fn resolve(value: Option<f32>, percentage: bool, extent: f32) -> Option<f32> {
    value.map(|v| {
        if percentage {
            (v / 100.) * extent.max(0.)
        } else {
            v
        }
    })
}

// Adapted from MyGO ui/sticky.go::stick, revision 74c3f26d8725e839a611e7ce0ef38388a906db20.
// Copyright (c) 2026 MyGo contributors. MIT, see third_party/mygo-LICENSE.
fn sticky_shift(
    [low, high]: [f32; 2],
    margins: [f32; 2],
    parent: [f32; 2],
    port: [f32; 2],
    [start, end]: [Option<f32>; 2],
    end_wins: bool,
) -> f32 {
    let low = low - margins[0].min((low - parent[0]).max(0.));
    let high = high + margins[1].min((parent[1] - high).max(0.));
    let pin_start = |delta: f32| match start {
        Some(inset) if low + delta < port[0] + inset => {
            (port[0] + inset - low).min(delta.max(parent[1] - high))
        }
        _ => delta,
    };
    let pin_end = |delta: f32| match end {
        Some(inset) if high + delta > port[1] - inset => {
            (port[1] - inset - high).max(delta.min(parent[0] - low))
        }
        _ => delta,
    };
    if end_wins {
        pin_end(pin_start(0.))
    } else {
        pin_start(pin_end(0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_margin_that_fits_inside_the_parent_limits_travel() {
        let top = StickyInsets::new(Some(0.), None);
        // The next section leaves room for 17 pixels of travel, including
        // the 3-pixel bottom margin. The top margin already overflows its parent.
        assert_eq!(
            top.vertical_shift([-30., -10.], [50., 3.], [-40., 10.], [0., 100.]),
            17.
        );
        // A box that already overflows both parent edges cannot be displaced.
        assert_eq!(
            top.vertical_shift([-30., 20.], [4., 5.], [-20., 10.], [0., 100.]),
            0.
        );
        // A negative margin pulls the sticky border beyond the port edge.
        assert_eq!(
            top.vertical_shift([-30., -10.], [-5., 0.], [-40., 110.], [0., 100.]),
            25.
        );
    }
}
