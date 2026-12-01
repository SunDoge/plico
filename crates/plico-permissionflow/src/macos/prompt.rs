use super::*;
use block2::RcBlock;
use objc2::{
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{NSBundle, NSDictionary, NSNumber};
use std::time::Duration;

fn usage(key: &'static str) -> Result<(), Error> {
    let b = NSBundle::mainBundle();
    if b.bundlePath().to_string().ends_with(".app")
        && b.objectForInfoDictionaryKey(&NSString::from_str(key))
            .is_none()
    {
        return Err(Error::UsageDescription { key });
    }
    Ok(())
}

pub(super) fn request(p: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    use Permission::*;
    let initial = check(p)?;
    if initial == Status::Granted {
        return Ok(initial);
    }
    autoreleasepool(|_| unsafe {
        // Retain the EventKit store / Bluetooth manager throughout the
        // asynchronous authorization flow. The OS copies its completion block.
        let _owner: Option<Retained<AnyObject>> = match p {
            Accessibility => {
                let key = NSString::from_str("AXTrustedCheckOptionPrompt");
                let opts =
                    NSDictionary::from_retained_objects(&[&*key], &[NSNumber::new_bool(true)]);
                return Ok(granted(AXIsProcessTrustedWithOptions(
                    Retained::as_ptr(&opts).cast(),
                )));
            }
            ScreenRecording => return Ok(granted(CGRequestScreenCaptureAccess())),
            InputMonitoring => return Ok(granted(CGRequestListenEventAccess())),
            _ if initial != Status::NotDetermined => return Ok(initial),
            Microphone | Camera => {
                usage(if p == Camera {
                    "NSCameraUsageDescription"
                } else {
                    "NSMicrophoneUsageDescription"
                })?;
                let completed = RcBlock::new(|_: Bool| {});
                let _: () = msg_send![class!(AVCaptureDevice), requestAccessForMediaType: media_type(p), completionHandler: &*completed];
                None
            }
            Calendars | Reminders => {
                let modern: bool = msg_send![class!(EKEventStore), instancesRespondToSelector: sel!(requestFullAccessToEventsWithCompletion:)];
                usage(match (p == Calendars, modern) {
                    (true, true) => "NSCalendarsFullAccessUsageDescription",
                    (true, false) => "NSCalendarsUsageDescription",
                    (false, true) => "NSRemindersFullAccessUsageDescription",
                    (false, false) => "NSRemindersUsageDescription",
                })?;
                let store: Retained<AnyObject> = msg_send![class!(EKEventStore), new];
                let complete = RcBlock::new(|_: Bool, _: *mut AnyObject| {});
                match (modern, p) {
                    (true, Calendars) => {
                        let _: () =
                            msg_send![&*store, requestFullAccessToEventsWithCompletion: &*complete];
                    }
                    (true, _) => {
                        let _: () = msg_send![&*store, requestFullAccessToRemindersWithCompletion: &*complete];
                    }
                    _ => {
                        let _: () = msg_send![&*store, requestAccessToEntityType: usize::from(p == Reminders), completion: &*complete];
                    }
                }
                Some(store)
            }
            Bluetooth => {
                usage("NSBluetoothAlwaysUsageDescription")?;
                let manager: objc2::rc::Allocated<AnyObject> =
                    msg_send![class!(CBCentralManager), alloc];
                let manager = msg_send![manager, initWithDelegate: std::ptr::null::<AnyObject>(), queue: std::ptr::null::<AnyObject>()];
                Some(manager)
            }
            _ => return Ok(initial),
        };
        crate::wait::while_pending(
            cancel,
            || check(p),
            Duration::from_millis(250),
            |s| s == Status::NotDetermined,
        )
    })
}
