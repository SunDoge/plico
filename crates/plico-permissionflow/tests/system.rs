use plico_permissionflow::Permission;
#[cfg(windows)]
use plico_permissionflow::Status;
#[cfg(target_os = "linux")]
use plico_permissionflow::{Cancellation, guide, open_settings, wait};
#[cfg(any(target_os = "linux", windows))]
use plico_permissionflow::{Error, allowed, check, request};

#[test]
fn permission_catalogs_preserve_system_order_and_unique_identifiers() {
    let ids = |items: &[Permission]| items.iter().map(|p| p.id()).collect::<Vec<_>>().join(",");
    assert_eq!(
        ids(&Permission::DESKTOP),
        "accessibility,screen-recording,input-monitoring,full-disk-access,app-management,developer-tools,microphone,camera,calendars,reminders,bluetooth,media-apple-music"
    );
    assert_eq!(
        ids(&Permission::MOBILE),
        "camera,microphone,photos,contacts,notifications,location,bluetooth,calendars"
    );
    for p in Permission::DESKTOP.into_iter().chain(Permission::MOBILE) {
        assert!(!p.title().is_empty());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_permissions_are_ungated_and_system_requests_do_not_launch_any_ui() {
    for p in Permission::DESKTOP {
        assert!(allowed(p));
        let cancel = Cancellation::default();
        for result in [check(p), request(p), wait(p, &cancel), guide(p, &cancel)] {
            assert!(matches!(result, Err(Error::Unsupported)));
        }
        assert!(matches!(open_settings(p), Err(Error::Unsupported)));
    }
}

#[cfg(windows)]
#[test]
fn windows_checks_real_consent_switches_without_requesting_device_access() {
    for p in [Permission::Camera, Permission::Microphone] {
        let s = check(p).unwrap();
        assert!(matches!(s, Status::Granted | Status::Denied));
        assert_eq!(request(p).unwrap(), s);
        assert_eq!(allowed(p), s == Status::Granted);
    }
    assert!(matches!(
        check(Permission::Accessibility),
        Err(Error::Unsupported)
    ));
    assert!(allowed(Permission::Accessibility));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_returns_unknown_where_the_system_cannot_report_consent() {
    use plico_permissionflow::{Status, allowed, check};
    for p in [
        Permission::AppManagement,
        Permission::DeveloperTools,
        Permission::MediaAppleMusic,
    ] {
        assert_eq!(check(p).unwrap(), Status::Unknown);
        assert!(!allowed(p));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_reads_avfoundation_authorization_without_presenting_a_prompt() {
    use plico_permissionflow::{Status, check};
    for p in [Permission::Camera, Permission::Microphone] {
        assert!(matches!(
            check(p).unwrap(),
            Status::NotDetermined | Status::Denied | Status::Granted
        ));
    }
}

#[cfg(target_os = "ios")]
#[test]
fn ios_reads_framework_authorizations_without_prompting() {
    use plico_permissionflow::{Error, Status, check};
    for permission in [
        Permission::Camera,
        Permission::Microphone,
        Permission::Contacts,
    ] {
        assert!(matches!(
            check(permission),
            Ok(Status::NotDetermined | Status::Granted | Status::Denied)
        ));
    }
    // The read/write access-level selector was introduced in iOS 14.
    assert!(check(Permission::Photos).is_ok());
    for permission in [
        Permission::Location,
        Permission::Bluetooth,
        Permission::Calendars,
    ] {
        assert!(matches!(check(permission), Err(Error::Unsupported)));
    }
}

#[cfg(target_os = "ios")]
#[test]
fn ios_request_checks_missing_usage_description_before_touching_the_device() {
    use objc2_foundation::{NSBundle, NSString};
    use plico_permissionflow::{Error, request};
    for (p, key) in [
        (Permission::Camera, "NSCameraUsageDescription"),
        (Permission::Microphone, "NSMicrophoneUsageDescription"),
        (Permission::Photos, "NSPhotoLibraryUsageDescription"),
        (Permission::Contacts, "NSContactsUsageDescription"),
    ] {
        if NSBundle::mainBundle()
            .objectForInfoDictionaryKey(&NSString::from_str(key))
            .is_none()
        {
            assert!(matches!(request(p),Err(Error::UsageDescription{key:missing}) if missing==key));
        }
    }
}
