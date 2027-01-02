//! Keep the native traffic lights centered in full-size content windows.
use objc2_app_kit::{NSWindow, NSWindowButton, NSWindowStyleMask};

pub(super) fn align(window: &NSWindow, points: u32) {
    let style = window.styleMask();
    if points == 0
        || !style.contains(NSWindowStyleMask::FullSizeContentView)
        || style.contains(NSWindowStyleMask::FullScreen)
    {
        return;
    }
    let Some(close) = window.standardWindowButton(NSWindowButton::CloseButton) else {
        return;
    };
    // SAFETY: AppKit owns this hierarchy. Obtain retained references on the
    // main thread for this layout only; AppKit can rebuild it on style changes.
    let Some(bar) = (unsafe { close.superview() }) else {
        return;
    };
    // SAFETY: As above. Never resize the root frame view.
    let Some(container) = (unsafe { bar.superview() }) else {
        return;
    };
    // SAFETY: The container is retained for the duration of this check.
    if unsafe { container.superview() }.is_none() {
        return;
    }

    // As in MyGO internal/darwin/window.go, extend the titlebar container
    // first so AppKit hit testing includes the buttons at their new centers.
    let height = f64::from(points)
        .min(window.frame().size.height)
        .max(close.frame().size.height);
    let mut frame = container.frame();
    let original = frame;
    frame.size.height = height;
    frame.origin.y = window.frame().size.height - height;
    if frame != original {
        container.setFrame(frame);
    }
    for kind in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = window.standardWindowButton(kind) {
            let frame = button.frame();
            let mut origin = frame.origin;
            origin.y = (height - frame.size.height) * 0.5;
            if origin != frame.origin {
                button.setFrameOrigin(origin);
            }
        }
    }
}
