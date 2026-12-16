//! Compositor material behind the renderer. Keep native resources per window
//! and release them before the shell drops the corresponding window.
use std::sync::Arc;

use plico_renderer::source::WindowOptions;
use winit::window::Window;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
use macos as blur;
#[cfg(target_os = "linux")]
use wayland as blur;

pub(crate) struct WindowBackdrop {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    _blur: Option<blur::Blur>,
    #[cfg(target_os = "windows")]
    material: Option<windows::Backdrop>,
}

impl WindowBackdrop {
    pub(crate) fn install(window: &Arc<dyn Window>, options: &WindowOptions, height: u32) -> Self {
        #[cfg(not(target_os = "windows"))]
        let _ = height;
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let _ = (window, options);
        Self {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            _blur: match options.background {
                plico_renderer::platform::WindowBackground::Blurred => blur::install(window),
                _ => None,
            },
            #[cfg(target_os = "windows")]
            material: windows::Backdrop::install(
                window.as_ref(),
                options.background,
                options.decorations,
                height,
            ),
        }
    }

    // KWin and AppKit follow the surface automatically. DWM margins are physical pixels.
    pub(crate) fn sync(&mut self, window: &dyn Window, decorations: bool, height: u32) {
        #[cfg(target_os = "windows")]
        if let Some(material) = &mut self.material {
            material.sync(window, decorations, height);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (window, decorations, height);
    }
}
