use napi::bindgen_prelude::{Error, Result, Uint8Array};
use napi_derive::napi;
use plico_desktop::{CaptureOptions, CapturedFrame, GoldenTolerance};

use crate::session::Session;

#[napi(object)]
pub struct ScreenshotOptions {
    pub scale: Option<f64>,
    pub png_path: Option<String>,
}

#[napi(object, object_from_js = false)]
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    /// Premultiplied, row-major RGBA8 in physical pixels.
    pub rgba: Uint8Array,
}

#[napi(object)]
pub struct GoldenOptions {
    pub scale: Option<f64>,
    pub channel: Option<u32>,
    pub per_mille: Option<u32>,
}

impl GoldenOptions {
    pub(crate) fn settings(options: Option<Self>) -> Result<(f64, GoldenTolerance)> {
        let options = options.unwrap_or(Self {
            scale: None,
            channel: None,
            per_mille: None,
        });
        let tolerance = GoldenTolerance {
            channel: u8::try_from(options.channel.unwrap_or(0))
                .map_err(|_| Error::from_reason("channel must be in 0..255"))?,
            per_mille: u16::try_from(options.per_mille.unwrap_or(0))
                .map_err(|_| Error::from_reason("perMille must be in 0..1000"))?,
        };
        Ok((options.scale.unwrap_or(1.), tolerance))
    }
}

pub(crate) fn screenshot_result(
    frame: CapturedFrame,
    png_path: Option<String>,
) -> Result<Screenshot> {
    if let Some(path) = png_path {
        frame
            .write_png(path)
            .map_err(|error| Error::from_reason(error.to_string()))?;
    }
    Ok(Screenshot {
        width: frame.width(),
        height: frame.height(),
        rgba: frame.into_rgba().into(),
    })
}

impl Session {
    fn capture_frame(&mut self, scale: f64) -> Result<CapturedFrame> {
        self.tester
            .with_capture_source(|source, (width, height)| {
                self.capture.render(
                    source,
                    CaptureOptions {
                        width,
                        height,
                        scale,
                        settle_passes: 0,
                    },
                )
            })
            .map_err(|error| Error::from_reason(error.to_string()))
    }
}

#[napi]
impl Session {
    /// Capture the current virtual frame using the offscreen wgpu renderer.
    #[napi]
    pub fn screenshot(&mut self, options: Option<ScreenshotOptions>) -> Result<Screenshot> {
        let (scale, png_path) = options
            .map(|options| (options.scale.unwrap_or(1.), options.png_path))
            .unwrap_or((1., None));
        let frame = self.capture_frame(scale)?;
        screenshot_result(frame, png_path)
    }

    /// Explicitly create or update a PNG reference for the current virtual frame.
    #[napi]
    pub fn write_golden(&mut self, path: String, scale: Option<f64>) -> Result<()> {
        self.capture_frame(scale.unwrap_or(1.))?
            .write_golden(path)
            .map_err(|e| Error::from_reason(e.to_string()))
    }

    /// Compare against a PNG without transferring RGBA bytes to JavaScript.
    #[napi]
    pub fn match_golden(&mut self, path: String, options: Option<GoldenOptions>) -> Result<()> {
        let (scale, tolerance) = GoldenOptions::settings(options)?;
        self.capture_frame(scale)?
            .match_golden(path, tolerance)
            .map_err(|e| Error::from_reason(e.to_string()))
    }
}
