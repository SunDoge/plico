//! Own the Win32 clipboard with a message-only window. The check and clear share an OpenClipboard lock.
//! MyGO internal/windows/clipboard.go (MIT, 2b2ff53d) uses OLE for lazy providers.
use clipboard_win::{Clipboard, formats, options::NoClear, raw};
use std::{
    cell::OnceCell,
    ptr::{NonNull, null, null_mut},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowThreadProcessId, HWND_MESSAGE,
};

struct Owner(NonNull<std::ffi::c_void>);
impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: the owner lives on the thread that created this window.
        unsafe {
            DestroyWindow(self.0.as_ptr());
        }
    }
}

fn open() -> Result<Clipboard, String> {
    // Keep the selection independent of any particular application window.
    thread_local! { static OWNER: OnceCell<Owner> = const { OnceCell::new() }; }
    OWNER.with(|slot| {
        if slot.get().is_none() {
            // SAFETY: STATIC is a built-in Win32 class; the remaining pointers are optional.
            let window = unsafe {
                CreateWindowExW(
                    0,
                    windows_sys::w!("STATIC"),
                    null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    null_mut(),
                    null_mut(),
                    null(),
                )
            };
            let owner =
                NonNull::new(window).ok_or_else(|| std::io::Error::last_os_error().to_string())?;
            let _ = slot.set(Owner(owner));
        }
        Clipboard::new_attempts_for(slot.get().unwrap().0.as_ptr(), 10).map_err(|e| e.to_string())
    })
}

pub(super) fn clear() -> Result<(), String> {
    let _open = open()?;
    if let Some(owner) = raw::get_owner() {
        let mut pid = 0;
        // SAFETY: USER32 supplied the HWND. An invalid HWND leaves pid zero.
        unsafe {
            GetWindowThreadProcessId(owner.as_ptr(), &mut pid);
        }
        if pid == std::process::id() {
            raw::empty().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn format(name: &str) -> Result<u32, String> {
    clipboard_win::register_format(name)
        .map(std::num::NonZeroU32::get)
        .ok_or_else(|| format!("cannot register clipboard format {name}"))
}

pub(super) fn write(content: crate::ClipboardContent) -> Result<(), String> {
    if !content.files.is_empty() {
        let _open = open()?;
        raw::empty().map_err(|e| e.to_string())?;
        return raw::set_file_list_with(&content.files, NoClear).map_err(|e| e.to_string());
    }
    if let Some(image) = content.image {
        let (png, dib) = super::windows_image::encode(image)?;
        let png_format = format("PNG")?;
        let _open = open()?;
        raw::empty().map_err(|e| e.to_string())?;
        raw::set_without_clear(png_format, &png).map_err(|e| e.to_string())?;
        return raw::set_without_clear(formats::CF_DIBV5, &dib).map_err(|e| e.to_string());
    }
    // Preserve standard HTML's empty plain-text alternative, and the standard
    // fallback when an application requests an unrepresentable custom format.
    let mut plain = content.text;
    let had_custom = !content.formats.is_empty();
    let mut custom = Vec::with_capacity(content.formats.len());
    for (mime, bytes) in content.formats {
        let id = super::native_format(&mime)
            .ok_or_else(|| "invalid clipboard format name".to_owned())
            .and_then(format);
        match id {
            Ok(id) => custom.push((id, bytes)),
            Err(_) if plain.is_some() || content.html.is_some() => {
                custom.clear();
                break;
            }
            Err(message) => return Err(message),
        }
    }
    if plain.is_none() && content.html.is_some() && (!had_custom || custom.is_empty()) {
        plain = Some(String::new());
    }
    let html_format = content
        .html
        .as_ref()
        .map(|_| format("HTML Format"))
        .transpose()?;
    let _open = open()?;
    raw::empty().map_err(|e| e.to_string())?;
    if let Some(text) = plain {
        raw::set_string_with(&text, NoClear).map_err(|e| e.to_string())?;
    }
    if let (Some(fmt), Some(html)) = (html_format, content.html) {
        raw::set_html_with(fmt, &html, NoClear).map_err(|e| e.to_string())?;
    }
    for (fmt, bytes) in custom {
        raw::set_without_clear(fmt, &bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}
