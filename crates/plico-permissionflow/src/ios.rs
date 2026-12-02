//! iOS system prompts from MyGO plugins/permissionflow/ios at 2b2ff53d.
//! As on other hosts, request/guide run on a worker so UIKit's main queue stays live.
use super::{
    Cancellation, Error, Permission, Status,
    ios_status::{decode, reply, usage_key},
};
use block2::RcBlock;
use objc2::{
    MainThreadMarker, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool},
    sel,
};
use objc2_foundation::{NSBundle, NSDictionary, NSError, NSString, NSURL};
use objc2_ui_kit::{UIApplication, UIApplicationOpenSettingsURLString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNNotificationSettings, UNUserNotificationCenter,
};
use std::{ptr::NonNull, sync::mpsc, time::Duration};

fn media(p: Permission) -> Retained<NSString> {
    NSString::from_str(if p == Permission::Camera {
        "vide"
    } else {
        "soun"
    })
}

fn system_class(p: Permission) -> Option<&'static AnyClass> {
    let (framework, class) = match p {
        Permission::Camera | Permission::Microphone => ("AVFoundation", c"AVCaptureDevice"),
        Permission::Photos => ("Photos", c"PHPhotoLibrary"),
        Permission::Contacts => ("Contacts", c"CNContactStore"),
        _ => return None,
    };
    let path = NSString::from_str(&format!("/System/Library/Frameworks/{framework}.framework"));
    let bundle = NSBundle::bundleWithPath(&path)?;
    unsafe {
        bundle.load();
    }
    AnyClass::get(class)
}

fn read(p: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    if p == Permission::Notifications {
        let (tx, rx) = mpsc::channel();
        let callback = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // Apple supplies a valid object for the duration of its completion block.
            let _ = tx.send(unsafe { settings.as_ref() }.authorizationStatus().0);
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&callback);
        return decode(p, reply(rx, cancel, Status::Unknown)?).ok_or(Error::Unsupported);
    }
    if decode(p, 0).is_none() {
        return Err(Error::Unsupported);
    }
    let Some(class) = system_class(p) else {
        return Ok(Status::Unknown);
    };
    let code: isize = unsafe {
        match p {
            Permission::Camera | Permission::Microphone
                if class
                    .class_method(sel!(authorizationStatusForMediaType:))
                    .is_some() =>
            {
                msg_send![class,authorizationStatusForMediaType:&*media(p)]
            }
            Permission::Photos
                if class
                    .class_method(sel!(authorizationStatusForAccessLevel:))
                    .is_some() =>
            {
                msg_send![class,authorizationStatusForAccessLevel:2isize]
            }
            Permission::Contacts
                if class
                    .class_method(sel!(authorizationStatusForEntityType:))
                    .is_some() =>
            {
                msg_send![class,authorizationStatusForEntityType:0isize]
            }
            _ => return Ok(Status::Unknown),
        }
    };
    decode(p, code).ok_or(Error::Unsupported)
}

pub(crate) fn check(p: Permission) -> Result<Status, Error> {
    autoreleasepool(|_| read(p, &Cancellation::default()))
}

pub(crate) fn request(p: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    autoreleasepool(|_| {
        if let Some(key) = usage_key(p)
            && NSBundle::mainBundle()
                .objectForInfoDictionaryKey(&NSString::from_str(key))
                .is_none()
        {
            return Err(Error::UsageDescription { key });
        }
        let initial = read(p, cancel)?;
        cancel.pause(Duration::ZERO, initial)?;
        let (tx, rx) = mpsc::channel();
        if p == Permission::Notifications {
            let callback = RcBlock::new(move |_: Bool, _: *mut NSError| {
                let _ = tx.send(());
            });
            UNUserNotificationCenter::currentNotificationCenter()
                .requestAuthorizationWithOptions_completionHandler(
                    UNAuthorizationOptions::Alert
                        | UNAuthorizationOptions::Sound
                        | UNAuthorizationOptions::Badge,
                    &callback,
                );
        } else {
            let Some(class) = system_class(p) else {
                return Ok(initial);
            };
            unsafe {
                match p {
                    Permission::Camera | Permission::Microphone
                        if class
                            .class_method(sel!(requestAccessForMediaType:completionHandler:))
                            .is_some() =>
                    {
                        let callback = RcBlock::new(move |_: Bool| {
                            let _ = tx.send(());
                        });
                        let _: () = msg_send![class,requestAccessForMediaType:&*media(p),completionHandler:&*callback];
                    }
                    Permission::Photos
                        if class
                            .class_method(sel!(requestAuthorizationForAccessLevel:handler:))
                            .is_some() =>
                    {
                        let callback = RcBlock::new(move |_: isize| {
                            let _ = tx.send(());
                        });
                        let _: () = msg_send![class,requestAuthorizationForAccessLevel:2isize,handler:&*callback];
                    }
                    Permission::Contacts
                        if class
                            .instance_method(sel!(requestAccessForEntityType:completionHandler:))
                            .is_some() =>
                    {
                        let store: Retained<AnyObject> = msg_send![class, new];
                        let owner = store.clone();
                        let callback = RcBlock::new(move |_: Bool, _: *mut NSError| {
                            let _ = &owner;
                            let _ = tx.send(());
                        });
                        let _: () = msg_send![&*store,requestAccessForEntityType:0isize,completionHandler:&*callback];
                    }
                    _ => return Ok(initial),
                }
            }
        }
        reply(rx, cancel, initial)?;
        read(p, cancel)
    })
}

pub(crate) fn open_settings(_: Permission) -> Result<(), Error> {
    let open = || {
        autoreleasepool(|_| {
            let mtm = MainThreadMarker::new().expect("UIKit main queue");
            let url = NSURL::URLWithString(unsafe { UIApplicationOpenSettingsURLString })
                .ok_or(Error::Settings { code: 0 })?;
            unsafe {
                UIApplication::sharedApplication(mtm).openURL_options_completionHandler(
                    &url,
                    &NSDictionary::new(),
                    None,
                );
            }
            Ok(())
        })
    };
    if MainThreadMarker::new().is_some() {
        return open();
    }
    let mut result = Ok(());
    dispatch2::DispatchQueue::main().exec_sync(|| result = open());
    result
}
