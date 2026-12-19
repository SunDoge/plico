//! Compositor material behind the renderer. Keep native resources per window
//! and release them before the shell drops the corresponding window.

use plico_renderer::source::WindowOptions;
use raw_window_handle::HasWindowHandle;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
use macos as blur;

pub(crate) struct WindowBackdrop {
    #[cfg(target_os = "macos")]
    _blur: Option<blur::Blur>,
}

impl WindowBackdrop {
    pub(crate) fn install(window: &dyn HasWindowHandle, options: &WindowOptions) -> Self {
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let _ = (window, options);
        Self {
            #[cfg(target_os = "macos")]
            _blur: match options.background {
                plico_renderer::platform::WindowBackground::Blurred => blur::install(window),
                _ => None,
            },
        }
    }
}
