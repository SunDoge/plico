//! Read public window-server bounds and map them to AppKit screen points.
use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSRunningApplication, NSScreen};
use objc2_foundation::{NSArray, NSDictionary, NSPoint, NSRect, NSSize, NSString};

use crate::geometry::Rect;
impl From<NSRect> for Rect {
    fn from(r: NSRect) -> Self {
        Self {
            x: r.origin.x,
            y: r.origin.y,
            w: r.size.width,
            h: r.size.height,
        }
    }
}
impl From<Rect> for NSRect {
    fn from(r: Rect) -> Self {
        rect(r.x, r.y, r.w, r.h)
    }
}

type Properties = NSDictionary<NSString, AnyObject>;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative: u32) -> *mut NSArray<Properties>;
}

fn number(dict: &Properties, key: &str) -> f64 {
    dict.objectForKey(&NSString::from_str(key))
        .map_or(0., |v| unsafe { msg_send![&*v, doubleValue] })
}

pub(super) fn process() -> Option<(i32, bool)> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
        "com.apple.systempreferences",
    ));
    let app = apps.firstObject()?;
    Some((app.processIdentifier(), app.isActive()))
}

pub(super) fn frame(pid: i32, mtm: MainThreadMarker) -> Option<(NSRect, NSRect)> {
    // Copy returns a +1 CFArray, toll-free bridged to NSArray. Window names
    // are never requested; the owner, layer and bounds suffice.
    let list = unsafe { Retained::from_raw(CGWindowListCopyWindowInfo(1 | (1 << 4), 0)) }?;
    let mut best = None;
    let mut area = 0.;
    for win in list.iter() {
        if number(&win, "kCGWindowOwnerPID") as i32 != pid
            || number(&win, "kCGWindowLayer") != 0.
            || number(&win, "kCGWindowAlpha") <= 0.
        {
            continue;
        }
        let Some(bounds) = win.objectForKey(&NSString::from_str("kCGWindowBounds")) else {
            continue;
        };
        let bounds = unsafe { Retained::cast_unchecked::<Properties>(bounds) };
        let (w, h) = (number(&bounds, "Width"), number(&bounds, "Height"));
        if w > 320. && h > 240. && w * h > area {
            area = w * h;
            best = Some(rect(number(&bounds, "X"), number(&bounds, "Y"), w, h));
        }
    }
    let screens = NSScreen::screens(mtm);
    let settings = Rect::from(best?).flip(screens.firstObject()?.frame().size.height);
    let screen = settings.screen(screens.iter().map(|s| Rect::from(s.visibleFrame())))?;
    Some((settings.into(), screen.into()))
}

pub(super) fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub(super) fn panel_frame(settings: NSRect, screen: NSRect, height: f64) -> NSRect {
    Rect::from(settings).panel(screen.into(), height).into()
}
