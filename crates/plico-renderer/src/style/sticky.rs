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
