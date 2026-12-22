use napi::bindgen_prelude::{Error, Result, Uint8Array};
use napi_derive::napi;
use plico_desktop::CapturedFrame;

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
