use super::App;
#[cfg(not(target_os = "windows"))]
use clipboard_rs::ClipboardContent as NativeContent;
use clipboard_rs::{Clipboard, ClipboardContext};
use std::collections::BTreeMap;

mod discovery;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
pub(super) mod native;
#[cfg(target_os = "linux")]
mod ownership;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(any(target_os = "windows", test))]
mod windows_image;

impl App {
    pub(super) fn clear_owned_clipboard(&self) -> crate::EffectResult {
        #[cfg(target_os = "linux")]
        {
            #[cfg(feature = "wgpu")]
            if let Some(c) = &self.selection {
                return c.clear();
            }
            ownership::clear()
        }
        #[cfg(target_os = "windows")]
        {
            match windows::clear() {
                Ok(()) => crate::EffectResult::Unit,
                Err(message) => crate::EffectResult::Error {
                    code: crate::EffectErrorCode::PlatformFailure,
                    message,
                },
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            crate::EffectResult::Error {
                code: crate::EffectErrorCode::Unsupported,
                message: "conditional clipboard clear is unavailable on this platform".into(),
            }
        }
    }

    /// Open the platform clipboard on first use, returning it when available.
    pub(super) fn clipboard_mut(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = match arboard::Clipboard::new() {
                Ok(clipboard) => Some(clipboard),
                Err(error) => {
                    tracing::warn!(%error,"cannot initialize system clipboard");
                    None
                }
            };
        }
        self.clipboard.as_mut()
    }

    pub(super) fn read_clipboard_text(&mut self) -> Option<String> {
        match self.clipboard_mut()?.get_text() {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::warn!(%error,"cannot read clipboard text; no clipboard content logged");
                None
            }
        }
    }

    fn clipboard_formats(&mut self) -> Option<&ClipboardContext> {
        if self.clipboard_formats.is_none() {
            self.clipboard_formats = ClipboardContext::new()
                .inspect_err(|error| tracing::warn!(%error, "cannot initialize clipboard formats"))
                .ok();
        }
        self.clipboard_formats.as_ref()
    }

    pub(super) fn available_clipboard_formats(&mut self) -> Result<Vec<String>, String> {
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if let Some(c) = &self.selection {
            return Ok(c.formats());
        }
        let clipboard = self
            .clipboard_formats()
            .ok_or_else(|| "native clipboard is unavailable".to_owned())?;
        discovery::available(clipboard)
    }

    pub(super) fn read_clipboard_content(
        &mut self,
        requested: &[String],
    ) -> crate::ClipboardContent {
        let mut content = self.read_standard_clipboard_content();
        if !requested.is_empty()
            && let Some(clipboard) = self.clipboard_formats()
        {
            content.formats = read_formats(clipboard, requested);
        }
        content
    }

    fn read_standard_clipboard_content(&mut self) -> crate::ClipboardContent {
        use crate::ClipboardImage;
        let Some(clipboard) = self.clipboard_mut() else {
            return crate::ClipboardContent::default();
        };
        let text = clipboard.get().text().ok();
        let html = clipboard.get().html().ok();
        let files = clipboard
            .get()
            .file_list()
            .map(|paths| {
                paths
                    .into_iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        let image = clipboard.get().image().ok().map(|image| ClipboardImage {
            width: u32::try_from(image.width).unwrap_or(0),
            height: u32::try_from(image.height).unwrap_or(0),
            rgba: image.bytes.into_owned(),
        });
        crate::ClipboardContent {
            text,
            html,
            image,
            files,
            ..Default::default()
        }
    }

    pub(super) fn write_clipboard_content(
        &mut self,
        content: crate::ClipboardContent,
    ) -> crate::EffectResult {
        if content.is_empty() {
            return self.clear_owned_clipboard();
        }
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if let Some(c) = &self.selection {
            return c.write(content);
        }
        match self.write_representations(content) {
            Ok(()) => crate::EffectResult::Unit,
            Err(message) => crate::EffectResult::Error {
                code: crate::EffectErrorCode::PlatformFailure,
                message,
            },
        }
    }

    #[cfg(target_os = "windows")]
    fn write_representations(&mut self, content: crate::ClipboardContent) -> Result<(), String> {
        windows::write(content)
    }

    #[cfg(not(target_os = "windows"))]
    fn write_representations(&mut self, content: crate::ClipboardContent) -> Result<(), String> {
        if content.files.is_empty()
            && content.image.is_none()
            && !content.formats.is_empty()
            && let Some(clipboard) = self.clipboard_formats()
        {
            match write_formats(clipboard, &content) {
                Ok(()) => return Ok(()),
                Err(error) if content.text.is_none() && content.html.is_none() => {
                    return Err(error);
                }
                Err(error) => tracing::warn!(%error, "falling back to standard clipboard formats"),
            }
        }
        let clipboard = self
            .clipboard_mut()
            .ok_or_else(|| "native clipboard is unavailable".to_owned())?;
        if !content.files.is_empty() {
            return clipboard
                .set()
                .file_list(&content.files)
                .map_err(|error| format!("native clipboard file write failed: {error}"));
        }
        if let Some(image) = content.image {
            let expected = (image.width as usize)
                .checked_mul(image.height as usize)
                .and_then(|pixels| pixels.checked_mul(4))
                .ok_or_else(|| "clipboard image dimensions overflow".to_owned())?;
            if image.width == 0 || image.height == 0 || image.rgba.len() != expected {
                return Err("clipboard image must contain width * height RGBA pixels".into());
            }
            return clipboard
                .set()
                .image(arboard::ImageData {
                    width: image.width as usize,
                    height: image.height as usize,
                    bytes: image.rgba.into(),
                })
                .map_err(|error| format!("native clipboard image write failed: {error}"));
        }
        if let Some(html) = content.html {
            return clipboard
                .set()
                .html(html.as_str(), content.text.as_deref())
                .map_err(|error| format!("native clipboard HTML write failed: {error}"));
        }
        if let Some(text) = content.text {
            return clipboard
                .set()
                .text(text)
                .map_err(|error| format!("native clipboard text write failed: {error}"));
        }
        Err("clipboard content is empty".into())
    }
}

fn read_formats(clipboard: &ClipboardContext, requested: &[String]) -> BTreeMap<String, Vec<u8>> {
    requested
        .iter()
        .filter_map(|mime| {
            let native = native_format(mime)?;
            let bytes = clipboard
                .get_buffer(native)
                .or_else(|error| {
                    if native != mime {
                        clipboard.get_buffer(mime)
                    } else {
                        Err(error)
                    }
                })
                .ok()?;
            Some((mime.clone(), bytes))
        })
        .collect()
}

#[cfg(not(target_os = "windows"))]
fn write_formats(
    clipboard: &ClipboardContext,
    content: &crate::ClipboardContent,
) -> Result<(), String> {
    let mut contents = Vec::new();
    // Wayland derives UTF8_STRING and other text aliases from the first text
    // representation, so publish the plain alternative before HTML or Markdown.
    if let Some(text) = &content.text {
        contents.push(NativeContent::Text(text.clone()));
    }
    if let Some(html) = &content.html {
        contents.push(NativeContent::Html(html.clone()));
    }
    for (mime, bytes) in &content.formats {
        let native =
            native_format(mime).ok_or_else(|| "invalid clipboard format name".to_owned())?;
        contents.push(NativeContent::Other(native.to_owned(), bytes.clone()));
    }
    clipboard
        .set(contents)
        .map_err(|error| format!("native clipboard format write failed: {error}"))
}

fn native_format(mime: &str) -> Option<&str> {
    let (kind, subtype) = mime.split_once('/')?;
    let is_token = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'+-.^_`|~".contains(&c))
    };
    if !is_token(kind)
        || !is_token(subtype)
        || matches!(
            mime,
            "text/plain" | "text/html" | "image/png" | "text/uri-list"
        )
    {
        return None;
    }
    Some(match mime {
        #[cfg(target_os = "macos")]
        "text/markdown" => "net.daringfireball.markdown",
        #[cfg(target_os = "macos")]
        "text/rtf" => "public.rtf",
        #[cfg(target_os = "windows")]
        "text/rtf" => "Rich Text Format",
        _ => mime,
    })
}

#[cfg(all(target_os = "linux", feature = "x11-clipboard"))]
pub(super) use ownership::{clear as clear_x11_transfer, clear_window};
