use napi::bindgen_prelude::{Error, Result, Uint8Array};
use napi_derive::napi;
use plico_desktop::CaptureOptions;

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

#[napi]
impl Session {
    /// Capture the current virtual frame using the offscreen wgpu renderer.
    #[napi]
    pub fn screenshot(&mut self, options: Option<ScreenshotOptions>) -> Result<Screenshot> {
        let (scale, png_path) = options
            .map(|options| (options.scale.unwrap_or(1.), options.png_path))
            .unwrap_or((1., None));
        let frame = self
            .tester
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
            .map_err(|error| Error::from_reason(error.to_string()))?;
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
}
