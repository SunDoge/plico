//! MyGO ui/recorder.go:dipsFor at 2b2ff53d (MIT).
use super::{CaptureError, CaptureOptions, dimensions};

/// Exact capture target in physical pixels and its corresponding logical layout.
#[derive(Debug, Clone, Copy)]
pub struct CaptureViewport {
    pub(super) physical: (u32, u32),
    pub(super) logical: (f32, f32),
    pub(super) scale: f64,
    pub(super) settle_passes: usize,
}

impl CaptureViewport {
    /// Derive the layout DIP extent from an exact pixel target. Shutter samples and
    /// preroll can use zero settle passes to request one declaration per sample.
    pub fn from_physical(
        width: u32,
        height: u32,
        scale: f64,
        settle_passes: usize,
    ) -> Result<Self, CaptureError> {
        let scale = scale as f32;
        if !scale.is_finite() || scale <= 0. {
            return Err(CaptureError::InvalidOptions);
        }
        Ok(Self {
            physical: (width, height),
            logical: (dips_for(width, scale)?, dips_for(height, scale)?),
            scale: f64::from(scale),
            settle_passes,
        })
    }

    /// Layout extent delivered to the frame source.
    pub fn logical_size(self) -> (f32, f32) {
        self.logical
    }
}
impl TryFrom<CaptureOptions> for CaptureViewport {
    type Error = CaptureError;
    fn try_from(opts: CaptureOptions) -> Result<Self, CaptureError> {
        Ok(Self {
            physical: dimensions(opts.width, opts.height, opts.scale)?,
            logical: (opts.width as f32, opts.height as f32),
            scale: opts.scale,
            settle_passes: opts.settle_passes,
        })
    }
}

fn dips_for(pixels: u32, scale: f32) -> Result<f32, CaptureError> {
    let mut logical = pixels as f32 / scale;
    if pixels == 0 || !logical.is_finite() {
        return Err(CaptureError::InvalidOptions);
    }
    // A rounded f32 quotient can multiply back to one ULP above the edge.
    while f64::from((logical * scale).ceil()) > f64::from(pixels) {
        logical = logical.next_down();
    }
    if f64::from((logical * scale).ceil()) != f64::from(pixels) {
        return Err(CaptureError::InvalidOptions);
    }
    Ok(logical)
}
