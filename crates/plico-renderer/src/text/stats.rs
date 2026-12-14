use super::TextContext;

/// Paragraph routing and cache lookups during one frame build. These are
/// requests, not distinct strings or glyphs submitted by retained scenes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TextFrameStats {
    /// Successfully shaped by the host.
    pub native: u32,
    /// No host paragraph provider was installed.
    pub unavailable: u32,
    /// Provider lacks editing geometry, spans or tabular digits.
    pub unsupported: u32,
    /// Multiline ellipsis needs the portable implementation.
    pub multiline: u32,
    /// Provider attempted layout and returned an error.
    pub rejected: u32,
    /// Caller deliberately requested portable layout, including paint replay.
    pub explicit: u32,
    /// Native layout cache hits, excluding providers without telemetry.
    pub native_hits: u32,
    /// Native layout cache misses, excluding rejected requests.
    pub native_misses: u32,
    /// Parley shaping, ellipsis and line-clamp cache hits.
    pub parley_hits: u32,
    /// Parley shaping, ellipsis and line-clamp cache misses.
    pub parley_misses: u32,
}

impl TextFrameStats {
    /// Automatic routes to Parley, excluding deliberate portable requests.
    pub fn fallbacks(self) -> u32 {
        self.unavailable + self.unsupported + self.multiline + self.rejected
    }

    /// Fraction of observed layout cache lookups served without a miss.
    pub fn hit_rate(self) -> Option<f64> {
        let hits = self.native_hits + self.parley_hits;
        let total = hits + self.native_misses + self.parley_misses;
        (total != 0).then(|| f64::from(hits) / f64::from(total))
    }
}

impl TextContext {
    /// Snapshot requests since the last drain.
    pub fn text_stats(&self) -> TextFrameStats {
        self.stats
    }

    /// Drain the counters without invalidating any layout or glyph cache.
    pub fn take_text_stats(&mut self) -> TextFrameStats {
        std::mem::take(&mut self.stats)
    }
}
