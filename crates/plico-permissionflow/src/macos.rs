//! System privacy gates from MyGO plugins/permissionflow/permissionflow_darwin.go.
use super::{Cancellation, Error, Permission, Status};
use objc2::rc::autoreleasepool;
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;
use std::io::ErrorKind;

pub(super) mod guide;
mod prompt;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> bool;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: &'static NSString;
    static AVMediaTypeVideo: &'static NSString;
}
#[link(name = "EventKit", kind = "framework")]
unsafe extern "C" {}
#[link(name = "CoreBluetooth", kind = "framework")]
unsafe extern "C" {}

fn media_type(p: Permission) -> &'static NSString {
    // Constants exported by AVFoundation live for the life of the process.
    unsafe {
        if p == Permission::Camera {
            AVMediaTypeVideo
        } else {
            AVMediaTypeAudio
        }
    }
}

fn auth(value: isize) -> Status {
    match value {
        0 => Status::NotDetermined,
        3 => Status::Granted,
        _ => Status::Denied,
    }
}

fn granted(ok: bool) -> Status {
    if ok { Status::Granted } else { Status::Denied }
}

fn disk_access() -> Status {
    let Some(home) = std::env::home_dir() else {
        return Status::Unknown;
    };
    match std::fs::File::open(home.join("Library/Application Support/com.apple.TCC/TCC.db")) {
        Ok(_) => return Status::Granted,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return Status::Denied,
        _ => {}
    }
    match std::fs::read_dir(home.join("Library/Safari")) {
        Ok(_) => Status::Granted,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Status::Denied,
        _ => Status::Unknown,
    }
}

pub(crate) fn check(p: Permission) -> Result<Status, Error> {
    use Permission::*;
    Ok(autoreleasepool(|_| unsafe {
        match p {
            Accessibility => granted(AXIsProcessTrusted()),
            ScreenRecording => granted(CGPreflightScreenCaptureAccess()),
            InputMonitoring => granted(CGPreflightListenEventAccess()),
            FullDiskAccess => disk_access(),
            Camera | Microphone => auth(
                msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: media_type(p)],
            ),
            Calendars | Reminders => auth(
                msg_send![class!(EKEventStore), authorizationStatusForEntityType: usize::from(p == Reminders)],
            ),
            Bluetooth => {
                let supported: bool =
                    msg_send![class!(CBManager), respondsToSelector: sel!(authorization)];
                if supported {
                    auth(msg_send![class!(CBManager), authorization])
                } else {
                    Status::Unknown
                }
            }
            _ => Status::Unknown,
        }
    }))
}

pub(crate) fn request(p: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    prompt::request(p, cancel)
}

pub(crate) fn open_settings(p: Permission) -> Result<(), Error> {
    use Permission::*;
    let anchor = match p {
        Accessibility => "Accessibility",
        ScreenRecording => "ScreenCapture",
        InputMonitoring => "ListenEvent",
        FullDiskAccess => "AllFiles",
        AppManagement => "AppBundles",
        DeveloperTools => "DevTools",
        Microphone => "Microphone",
        Camera => "Camera",
        Calendars => "Calendars",
        Reminders => "Reminders",
        Bluetooth => "Bluetooth",
        MediaAppleMusic => "Media",
        _ => return Err(Error::Unsupported),
    };
    let uri = format!("x-apple.systempreferences:com.apple.preference.security?Privacy_{anchor}");
    let mut opened = false;
    let open = || {
        autoreleasepool(|_| {
            if let Some(url) = objc2_foundation::NSURL::URLWithString(&NSString::from_str(&uri)) {
                opened = objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url);
            }
        })
    };
    if objc2::MainThreadMarker::new().is_some() {
        let mut open = open;
        open();
    } else {
        dispatch2::DispatchQueue::main().exec_sync(open);
    }
    if opened {
        Ok(())
    } else {
        Err(Error::Settings { code: 0 })
    }
}
