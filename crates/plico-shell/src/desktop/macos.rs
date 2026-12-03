use objc2::MainThreadMarker;
use objc2_foundation::{NSCopying, NSSize, NSString};
use tray_icon::TrayIcon;

const STATUS_ICON_HEIGHT: f64 = 18.0;

pub(super) fn configure_status_item(icon: &TrayIcon, title: &str) -> Result<(), String> {
    let main_thread = MainThreadMarker::new().ok_or("status item requires the main thread")?;
    let item = icon.ns_status_item().ok_or("missing AppKit status item")?;
    let button = item
        .button(main_thread)
        .ok_or("missing status item button")?;
    let image = button.image().ok_or("missing status item image")?.copy();
    let size = image.size();
    // Set a logical size while preserving the original pixels for Retina displays.
    image.setSize(NSSize::new(
        size.width * STATUS_ICON_HEIGHT / size.height,
        STATUS_ICON_HEIGHT,
    ));
    image.setAccessibilityDescription(Some(&NSString::from_str(title)));
    button.setImage(Some(&image));
    Ok(())
}

pub(super) fn status_item_visible(icon: &TrayIcon) -> bool {
    icon.ns_status_item().is_some_and(|item| item.isVisible())
}
