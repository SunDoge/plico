//! Typed access to each mounted test window's virtual clipboard.
use crate::{session::Session, tree_controls::TreeSession};
use napi::bindgen_prelude::{Error, Result, Uint8Array};
use napi_derive::napi;
use plico::ClipboardContent;
use plico_renderer::platform::ClipboardImage;
use std::collections::BTreeMap;

#[napi(object)]
pub struct ClipboardPixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Uint8Array,
}

#[napi(object)]
pub struct ClipboardData {
    pub text: Option<String>,
    pub html: Option<String>,
    pub formats: Option<BTreeMap<String, Uint8Array>>,
    pub files: Option<Vec<String>>,
    pub image: Option<ClipboardPixels>,
}

#[napi]
impl Session {
    /// Read the plain-text representation (empty for a clipboard without text).
    #[napi]
    pub fn clipboard(&self) -> String {
        self.tester
            .clipboard()
            .and_then(|data| data.text.clone())
            .unwrap_or_default()
    }

    /// Replace every representation with new plain text.
    #[napi]
    pub fn set_clipboard(&mut self, text: String) {
        self.tester.set_clipboard(ClipboardContent {
            text: Some(text),
            ..Default::default()
        });
    }

    #[napi]
    pub fn clipboard_data(&self) -> ClipboardData {
        let data = self
            .tester
            .clipboard()
            .expect("Session owns an in-memory clipboard");
        data.into()
    }

    #[napi]
    pub fn set_clipboard_data(&mut self, data: ClipboardData) -> Result<()> {
        self.tester.set_clipboard(data.try_into()?);
        Ok(())
    }
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn clipboard(&self) -> String {
        self.clipboard.content().text.clone().unwrap_or_default()
    }

    #[napi]
    pub fn set_clipboard(&mut self, text: String) {
        self.clipboard.replace(ClipboardContent {
            text: Some(text),
            ..Default::default()
        });
    }

    #[napi]
    pub fn clipboard_data(&self) -> ClipboardData {
        self.clipboard.content().into()
    }

    #[napi]
    pub fn set_clipboard_data(&mut self, data: ClipboardData) -> Result<()> {
        self.clipboard.replace(data.try_into()?);
        Ok(())
    }
}

impl From<&ClipboardContent> for ClipboardData {
    fn from(data: &ClipboardContent) -> Self {
        ClipboardData {
            text: data.text.clone(),
            html: data.html.clone(),
            files: (!data.files.is_empty()).then(|| data.files.clone()),
            formats: (!data.formats.is_empty()).then(|| {
                data.formats
                    .iter()
                    .map(|(mime, bytes)| (mime.clone(), bytes.clone().into()))
                    .collect()
            }),
            image: data.image.as_ref().map(|image| ClipboardPixels {
                width: image.width,
                height: image.height,
                rgba: image.rgba.clone().into(),
            }),
        }
    }
}

impl TryFrom<ClipboardData> for ClipboardContent {
    type Error = Error;

    fn try_from(data: ClipboardData) -> Result<Self> {
        let image = data
            .image
            .map(|pixels| {
                let len = u64::from(pixels.width) * u64::from(pixels.height);
                if len.checked_mul(4) != Some(pixels.rgba.len() as u64) {
                    return Err(Error::from_reason(
                        "clipboard image must contain width × height × 4 RGBA bytes",
                    ));
                }
                Ok(ClipboardImage {
                    width: pixels.width,
                    height: pixels.height,
                    rgba: pixels.rgba.to_vec(),
                })
            })
            .transpose()?;
        Ok(ClipboardContent {
            text: data.text,
            html: data.html,
            files: data.files.unwrap_or_default(),
            image,
            formats: data
                .formats
                .unwrap_or_default()
                .into_iter()
                .map(|(mime, bytes)| (mime, bytes.to_vec()))
                .collect(),
        })
    }
}
