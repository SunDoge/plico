use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;

use super::TreeSession;

impl TreeSession {
    fn capture_frame(&mut self, scale: f64) -> Result<plico_desktop::CapturedFrame> {
        let (width, height) = self.tester.viewport_size();
        let frame = self
            .capture
            .render_with_text(
                &mut self.tester.source,
                &mut self.tester.text,
                plico_desktop::CaptureOptions {
                    width,
                    height,
                    scale,
                    settle_passes: 0,
                },
            )
            .map_err(|error| Error::from_reason(error.to_string()))?;
        self.tester.frame();
        Ok(frame)
    }
}

#[napi]
impl TreeSession {
    /// Capture the retained frame using the offscreen wgpu renderer.
    #[napi]
    pub fn screenshot(
        &mut self,
        options: Option<crate::capture::ScreenshotOptions>,
    ) -> Result<crate::capture::Screenshot> {
        let (scale, png_path) = options
            .map(|options| (options.scale.unwrap_or(1.), options.png_path))
            .unwrap_or((1., None));
        crate::capture::screenshot_result(self.capture_frame(scale)?, png_path)
    }

    /// Explicitly create or update a PNG reference for the retained frame.
    #[napi]
    pub fn write_golden(&mut self, path: String, scale: Option<f64>) -> Result<()> {
        self.capture_frame(scale.unwrap_or(1.))?
            .write_golden(path)
            .map_err(|error| Error::from_reason(error.to_string()))
    }

    /// Compare the retained frame against a PNG in the native addon.
    #[napi]
    pub fn match_golden(
        &mut self,
        path: String,
        options: Option<crate::capture::GoldenOptions>,
    ) -> Result<()> {
        let (scale, tolerance) = crate::capture::GoldenOptions::settings(options)?;
        self.capture_frame(scale)?
            .match_golden(path, tolerance)
            .map_err(|error| Error::from_reason(error.to_string()))
    }
}
