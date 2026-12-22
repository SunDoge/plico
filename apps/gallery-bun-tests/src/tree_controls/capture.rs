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
}
