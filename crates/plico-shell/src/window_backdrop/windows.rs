//! Desktop Acrylic and Mica behind the DirectComposition surface.
use plico_renderer::platform::WindowBackground;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Graphics::Dwm::{
        DWM_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW,
        DWMWA_SYSTEMBACKDROP_TYPE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    },
    UI::Controls::MARGINS,
};
use winit::window::Window;

fn material(background: WindowBackground) -> Option<DWM_SYSTEMBACKDROP_TYPE> {
    match background {
        WindowBackground::Blurred => Some(DWMSBT_TRANSIENTWINDOW),
        WindowBackground::Mica => Some(DWMSBT_MAINWINDOW),
        WindowBackground::MicaAlt => Some(DWMSBT_TABBEDWINDOW),
        WindowBackground::Transparent | WindowBackground::Opaque => None,
    }
}

// MyGO internal/windows/window.go, glassMargins (MIT, 492277acc).
// Extending from below keeps DWM caption buttons out of a custom titlebar.
fn extension(decorations: bool, maximized: bool, height: u32) -> i32 {
    if decorations && !maximized {
        -1
    } else {
        height.clamp(1, i32::MAX as u32) as i32
    }
}

pub(crate) struct Backdrop {
    extension: i32,
}

impl Backdrop {
    pub(crate) fn install(
        window: &dyn Window,
        background: WindowBackground,
        decorations: bool,
        height: u32,
    ) -> Option<Self> {
        let kind = material(background)?;
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the shell owns the HWND on the event thread. DWM reads a
        // single DWM_SYSTEMBACKDROP_TYPE synchronously.
        let result = unsafe {
            DwmSetWindowAttribute(
                handle.hwnd.get() as _,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                (&raw const kind).cast(),
                size_of_val(&kind) as u32,
            )
        };
        if result < 0 {
            tracing::warn!(
                ?background,
                result,
                "DWM backdrop unavailable; preserving window alpha"
            );
            return None;
        }
        let mut backdrop = Self { extension: 0 };
        backdrop.sync(window, decorations, height);
        Some(backdrop)
    }

    pub(crate) fn sync(&mut self, window: &dyn Window, decorations: bool, height: u32) {
        let next = extension(decorations, window.is_maximized(), height);
        if self.extension == next {
            return;
        }
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let side = next.min(0);
        let margins = MARGINS {
            cxLeftWidth: side,
            cxRightWidth: side,
            cyTopHeight: side,
            cyBottomHeight: next,
        };
        // SAFETY: the borrowed window remains alive for the synchronous call.
        let result = unsafe { DwmExtendFrameIntoClientArea(handle.hwnd.get() as _, &margins) };
        if result >= 0 {
            self.extension = next;
        } else {
            tracing::warn!(
                result,
                "DWM could not extend the backdrop into the client area"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows_window_frame::attributes;
    #[test]
    fn backdrop_policy_preserves_plain_windows_and_custom_titlebars() {
        assert_eq!(material(WindowBackground::Opaque), None);
        assert_eq!(material(WindowBackground::Transparent), None);
        assert_eq!(
            material(WindowBackground::Blurred),
            Some(DWMSBT_TRANSIENTWINDOW)
        );
        assert_eq!(material(WindowBackground::Mica), Some(DWMSBT_MAINWINDOW));
        assert_eq!(
            material(WindowBackground::MicaAlt),
            Some(DWMSBT_TABBEDWINDOW)
        );
        assert_eq!(extension(true, false, 720), -1);
        assert_eq!(extension(true, true, 720), 720);
        assert_eq!(extension(false, false, 900), 900);
    }

    #[test]
    #[ignore = "requires a Windows 11 22H2+ desktop with DWM"]
    fn native_acrylic_accepts_a_direct_composition_window() {
        use winit::{
            application::ApplicationHandler,
            event::WindowEvent,
            event_loop::{ActiveEventLoop, EventLoop},
            platform::windows::EventLoopBuilderExtWindows,
            window::{WindowAttributes, WindowId},
        };

        struct Probe;
        impl ApplicationHandler for Probe {
            fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
                let attrs = WindowAttributes::default()
                    .with_visible(false)
                    .with_transparent(true)
                    .with_platform_attributes(Box::new(
                        attributes(true, true, 0).with_no_redirection_bitmap(true),
                    ));
                let window = event_loop.create_window(attrs).unwrap();
                let mut backdrop =
                    Backdrop::install(window.as_ref(), WindowBackground::Blurred, true, 360)
                        .expect("DWM declined Desktop Acrylic");
                assert_eq!(backdrop.extension, -1);
                window.set_decorations(false);
                backdrop.sync(window.as_ref(), false, 360);
                assert_eq!(backdrop.extension, 360);
                backdrop.sync(window.as_ref(), false, 480);
                assert_eq!(backdrop.extension, 480);
                event_loop.exit();
            }
            fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
        }
        let mut builder = EventLoop::builder();
        builder.with_any_thread(true);
        builder.build().unwrap().run_app(Probe).unwrap();
    }
}
