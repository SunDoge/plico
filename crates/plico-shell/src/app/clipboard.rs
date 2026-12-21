use super::App;
#[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
mod system;
#[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
pub(super) use system::Backend;
mod discovery;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
pub(super) mod native;
#[cfg(all(target_os = "linux", feature = "system-clipboard"))]
mod ownership;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(any(target_os = "windows", test))]
mod windows_image;

impl App {
    #[cfg(all(target_os = "linux", not(feature = "system-clipboard")))]
    pub(super) fn clipboard_unavailable() -> crate::EffectResult {
        crate::EffectResult::Error {
            code: crate::EffectErrorCode::Unsupported,
            message: "window has no native clipboard".into(),
        }
    }

    pub(super) fn clear_owned_clipboard(&self) -> crate::EffectResult {
        #[cfg(target_os = "linux")]
        {
            #[cfg(feature = "wgpu")]
            if let Some(c) = &self.selection {
                return c.clear();
            }
            #[cfg(feature = "system-clipboard")]
            return ownership::clear();
            #[cfg(not(feature = "system-clipboard"))]
            Self::clipboard_unavailable()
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

    pub(super) fn available_clipboard_formats(&mut self) -> Result<Vec<String>, String> {
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if let Some(c) = &self.selection {
            return Ok(c.formats());
        }
        #[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
        return self.system_formats();
        #[cfg(all(target_os = "linux", not(feature = "system-clipboard")))]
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
        #[cfg(all(target_os = "linux", not(feature = "system-clipboard")))]
        return Self::clipboard_unavailable();
        #[cfg(any(not(target_os = "linux"), feature = "system-clipboard"))]
        match self.write_representations(content) {
            Ok(()) => crate::EffectResult::Unit,
            Err(message) => crate::EffectResult::Error {
                code: crate::EffectErrorCode::PlatformFailure,
                message,
            },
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
