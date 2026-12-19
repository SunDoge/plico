//! Compositor material behind the renderer. Keep native resources per window
//! and release them before the shell drops the corresponding window.
use std::sync::Arc;

use plico_renderer::source::WindowOptions;
use winit::window::Window;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
use macos as blur;

pub(crate) struct WindowBackdrop {
    #[cfg(target_os = "macos")]
    _blur: Option<blur::Blur>,
}

impl WindowBackdrop {
    pub(crate) fn install(window: &Arc<dyn Window>, options: &WindowOptions) -> Self {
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
