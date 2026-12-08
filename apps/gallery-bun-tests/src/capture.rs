use napi::bindgen_prelude::{Error, Result, Uint8Array};
use napi_derive::napi;
use plico_desktop::{CapturedFrame, GoldenTolerance};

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
