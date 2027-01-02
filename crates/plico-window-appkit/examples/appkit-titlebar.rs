//! Measure native controls on the AppKit main thread without showing a window.
#[cfg(target_os = "macos")]
#[path = "../src/driver/window/titlebar.rs"]
mod titlebar;

#[cfg(target_os = "macos")]
fn main() {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::*;
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let mtm = MainThreadMarker::new().unwrap();
    let _app = NSApplication::sharedApplication(mtm);
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    // SAFETY: AppKit is initialized on the main thread. Rust owns the window.
    let window = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::default(), NSSize::new(900., 600.)),
            style | NSWindowStyleMask::FullSizeContentView,
            NSBackingStoreType::Buffered,
            false,
        );
        w.setReleasedWhenClosed(false);
        w
    };
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    let kinds = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ];
    let positions = || {
        kinds.map(|kind| {
            let button = window.standardWindowButton(kind).unwrap();
            let rect = button.convertRect_toView(button.bounds(), None);
            let center = NSPoint::new(
                rect.origin.x + rect.size.width / 2.,
                rect.origin.y + rect.size.height / 2.,
            );
            // SAFETY: The window owns the content view and its parent throughout the probe.
            let root = unsafe { window.contentView().unwrap().superview().unwrap() };
            assert_eq!(root.hitTest(center).as_deref(), Some(&**button as &NSView));
            (center.x, window.frame().size.height - center.y)
        })
    };
    let initial = positions();
    for height in [50, 75, 44, 39, 50] {
        window.setContentSize(NSSize::new(900., 500. + f64::from(height)));
        titlebar::align(&window, height);
        window.displayIfNeeded();
        let content = window.contentView().unwrap();
        // SAFETY: The window still owns the frame hierarchy.
        let root = unsafe { content.superview().unwrap() };
        let sidebar = NSPoint::new(100., window.frame().size.height - f64::from(height) / 2.);
        let hit = root.hitTest(sidebar).unwrap();
        assert!(
            hit.isDescendantOf(&content),
            "header intercepted sidebar click: {hit:?}"
        );
        let actual = positions();
        println!("{height} pt: {actual:?}");
        for ((x, y), (old_x, _)) in actual.into_iter().zip(initial) {
            assert_eq!(x, old_x);
            assert!((2. * y - f64::from(height)).abs() <= 1.);
        }
    }
    window.setStyleMask(style);
    window.setTitlebarAppearsTransparent(false);
    window.setTitleVisibility(NSWindowTitleVisibility::Visible);
    assert_eq!(positions(), initial);
    window.close();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
