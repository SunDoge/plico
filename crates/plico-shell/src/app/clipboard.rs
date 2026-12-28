use super::App;
#[cfg(feature = "clipboard")]
mod system;
#[cfg(feature = "clipboard")]
pub(super) use system::Backend;
mod discovery;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
pub(super) mod native;
#[cfg(all(target_os = "linux", feature = "clipboard"))]
mod ownership;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(any(target_os = "windows", test))]
mod windows_image;

#[cfg(any(
    test,
    target_os = "windows",
    all(target_os = "linux", feature = "wgpu")
))]
fn encode_png(image: &crate::ClipboardImage) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    crate::renderer::write_rgba8_png(&mut png, [image.width, image.height], &image.rgba)
        .map_err(|e| e.to_string())?;
    Ok(png)
}

impl App {
    #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
    pub(super) fn clipboard_unavailable() -> crate::EffectResult {
        crate::EffectErrorCode::Unsupported.with_message("window has no native clipboard")
    }

    pub(super) fn clear_owned_clipboard(&self) -> crate::EffectResult {
        #[cfg(target_os = "linux")]
        {
            #[cfg(feature = "wgpu")]
            if let Some(c) = &self.selection {
                return c.clear();
            }
            #[cfg(feature = "clipboard")]
            return ownership::clear();
            #[cfg(not(feature = "clipboard"))]
            Self::clipboard_unavailable()
        }
        #[cfg(target_os = "windows")]
        {
            match windows::clear() {
                Ok(()) => crate::EffectResult::Unit,
                Err(message) => crate::EffectErrorCode::PlatformFailure.with_message(message),
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            crate::EffectErrorCode::Unsupported
                .with_message("conditional clipboard clear is unavailable on this platform")
        }
    }

    pub(super) fn available_clipboard_formats(&mut self) -> Result<Vec<String>, String> {
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if let Some(c) = &self.selection {
            return Ok(c.formats());
        }
        #[cfg(feature = "clipboard")]
        return self.system_formats();
        #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
        Err("native clipboard is unavailable".into())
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
        #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
        return Self::clipboard_unavailable();
        #[cfg(feature = "clipboard")]
        match self.write_representations(content) {
            Ok(()) => crate::EffectResult::Unit,
            Err(message) => crate::EffectErrorCode::PlatformFailure.with_message(message),
        }
    }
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
