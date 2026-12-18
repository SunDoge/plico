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

    #[cfg(target_os = "linux")]
    pub(crate) fn sync_frame(&mut self, size: [u32; 2], scale: f64, inset: f64, radius: u32) {
        if let Some(blur) = &mut self._blur {
            blur.sync_frame(
                size.map(|v| (f64::from(v) / scale).round() as i32),
                inset as i32,
                radius,
            );
        }
    }

    // DWM margins are physical pixels.
    pub(crate) fn sync(&mut self, window: &dyn Window, decorations: bool, height: u32) {
        #[cfg(target_os = "windows")]
        if let Some(material) = &mut self.material {
            material.sync(window, decorations, height);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (window, decorations, height);
    }
}
