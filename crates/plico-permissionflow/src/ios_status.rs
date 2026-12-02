//! PermissionFlowPlugin.swift, MyGO 2b2ff53d. Integer values are framework-specific.
use super::{Cancellation, Error, Permission, Status};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
pub(super) fn reply<T>(
    receiver: Receiver<T>,
    cancel: &Cancellation,
    initial: Status,
) -> Result<T, Error> {
    loop {
        cancel.pause(Duration::ZERO, initial)?;
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(value) => return Ok(value),
            Err(RecvTimeoutError::Disconnected) => return Err(Error::System),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

pub(super) fn decode(p: Permission, value: isize) -> Option<Status> {
    use Permission::*;
    Some(match (p, value) {
        (Camera | Microphone | Photos | Contacts | Notifications, 0) => Status::NotDetermined,
        (Notifications, 1) => Status::Denied,
        (Notifications, _) | (Camera | Microphone, 3) | (Contacts | Photos, 3 | 4) => {
            Status::Granted
        }
        (Camera | Microphone | Photos | Contacts, _) => Status::Denied,
        _ => return None,
    })
}
pub(super) fn usage_key(permission: Permission) -> Option<&'static str> {
    match permission {
        Permission::Camera => Some("NSCameraUsageDescription"),
        Permission::Microphone => Some("NSMicrophoneUsageDescription"),
        Permission::Photos => Some("NSPhotoLibraryUsageDescription"),
        Permission::Contacts => Some("NSContactsUsageDescription"),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::{decode, usage_key};
    use crate::{Permission::*, Status::*};

    #[test]
    fn completion_and_cancellation_do_not_require_the_prompt_to_close() {
        use super::*;
        use std::sync::mpsc;
        let (tx, rx) = mpsc::channel();
        tx.send(7).unwrap();
        assert_eq!(
            reply(rx, &Cancellation::default(), NotDetermined).unwrap(),
            7
        );
        let (tx, rx) = mpsc::channel::<()>();
        let cancel = Cancellation::default();
        cancel.cancel();
        assert!(matches!(
            reply(rx, &cancel, Denied),
            Err(Error::Cancelled { status: Denied })
        ));
        assert!(tx.send(()).is_err());
        let (tx, rx) = mpsc::channel::<()>();
        drop(tx);
        assert!(matches!(
            reply(rx, &Cancellation::default(), NotDetermined),
            Err(Error::System)
        ));
    }

    #[test]
    fn apple_status_codes_are_specific_to_each_framework() {
        for p in [Camera, Microphone, Contacts, Photos, Notifications] {
            assert_eq!(decode(p, 0), Some(NotDetermined));
            assert_eq!(decode(p, 1), Some(Denied));
            assert_eq!(decode(p, 3), Some(Granted));
        }
        for p in [Contacts, Photos] {
            assert_eq!(decode(p, 2), Some(Denied));
            assert_eq!(decode(p, 4), Some(Granted));
        }
        for p in [Camera, Microphone] {
            assert_eq!(decode(p, 4), Some(Denied));
        }
        for code in [2, 3, 4] {
            assert_eq!(decode(Notifications, code), Some(Granted));
        }
        for p in [Location, Bluetooth, Calendars] {
            assert_eq!(decode(p, 3), None);
        }
    }
    #[test]
    fn requesting_checks_only_the_matching_usage_description() {
        assert_eq!(usage_key(Camera), Some("NSCameraUsageDescription"));
        assert_eq!(usage_key(Microphone), Some("NSMicrophoneUsageDescription"));
        assert_eq!(usage_key(Photos), Some("NSPhotoLibraryUsageDescription"));
        assert_eq!(usage_key(Contacts), Some("NSContactsUsageDescription"));
        assert_eq!(usage_key(Notifications), None);
    }
}
