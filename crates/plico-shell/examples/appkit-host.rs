//! Smoke-test the desktop entry point on a Mac without requiring a Metal device.
#[cfg(all(target_os = "macos", feature = "wgpu"))]
fn main() -> plico_shell::Result<()> {
    use plico_renderer::{WakeCallback, WindowOptions, platform::initial_window_resource_key};
    use plico_shell::{EventLoopOptions, ExtensionContext, ShellExtension};
    use plico_tree::prelude::*;
    use raw_window_handle::RawWindowHandle;

    struct Empty;
    impl TreeView for Empty {
        fn show(&mut self, _: &mut Ui<'_>) {}
    }

    struct Probe(Option<std::sync::mpsc::Receiver<()>>);
    impl ShellExtension for Probe {
        fn initialize(&mut self, _: WakeCallback) -> Result<(), String> {
            Ok(())
        }
        fn initialize_with_context(
            &mut self,
            wake: WakeCallback,
            context: &mut ExtensionContext<'_>,
        ) -> Result<(), String> {
            let first = initial_window_resource_key(0);
            let second = initial_window_resource_key(1);
            for key in [first, second] {
                assert!(matches!(
                    context.window_handle(key),
                    Some(RawWindowHandle::AppKit(_))
                ));
                assert!(context.window_scale_factor(key).unwrap() > 0.);
            }
            assert!(context.resize_window(first, 720, 400));
            assert!(context.hide_window(second));
            assert!(context.window_handle(second).is_none());
            assert!(context.show_window(second));
            assert!(context.window_handle(second).is_some());
            assert!(context.hide_window(first));
            assert!(context.hide_window(second));
            let (tx, rx) = std::sync::mpsc::channel();
            self.0 = Some(rx);
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if tx.send(()).is_ok() {
                    wake();
                }
            });
            Ok(())
        }
        fn poll(&mut self, context: &mut ExtensionContext<'_>) {
            if self.0.as_ref().is_some_and(|rx| rx.try_recv().is_ok()) {
                context.exit();
            }
        }
    }
    let windows = (0..2)
        .map(|_| {
            (
                Box::new(TreeSource::new(Empty)) as Box<dyn plico_renderer::FrameSource>,
                WindowOptions::new(),
            )
        })
        .collect();
    let options = EventLoopOptions {
        extensions: vec![Box::new(Probe(None))],
        ..Default::default()
    };
    plico_shell::run_windows(windows, options)?;
    println!("AppKit host OK: two native handles, resize, hide, reopen, worker wake, exit");
    Ok(())
}

#[cfg(not(all(target_os = "macos", feature = "wgpu")))]
fn main() {
    eprintln!("This example requires macOS with the wgpu feature.");
}
