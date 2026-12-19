pub(super) use plico_window_win32::Backdrop;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows_window_frame::attributes;
    use plico_renderer::platform::WindowBackground;
    #[test]
    #[ignore = "requires a Windows 11 22H2+ desktop with DWM"]
    fn native_acrylic_accepts_a_direct_composition_window() {
        use raw_window_handle::HasWindowHandle;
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
                let mut backdrop = Backdrop::install(
                    window.window_handle().unwrap(),
                    WindowBackground::Blurred,
                    true,
                    360,
                )
                .expect("DWM declined Desktop Acrylic");
                assert_eq!(backdrop.extension(), -1);
                window.set_decorations(false);
                backdrop.sync(window.window_handle().unwrap(), false, 360);
                assert_eq!(backdrop.extension(), 360);
                backdrop.sync(window.window_handle().unwrap(), false, 480);
                assert_eq!(backdrop.extension(), 480);
                event_loop.exit();
            }
            fn window_event(&mut self, _: &dyn ActiveEventLoop, _: WindowId, _: WindowEvent) {}
        }
        let mut builder = EventLoop::builder();
        builder.with_any_thread(true);
        builder.build().unwrap().run_app(Probe).unwrap();
    }
}
