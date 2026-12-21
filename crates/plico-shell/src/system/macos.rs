//! Notifications run on the shell's worker threads. Like MyGO's internal/darwin/notify.go,
//! require a packaged app before touching the notification center.
use super::NotificationRequest;
use block2::{DynBlock, RcBlock};
use objc2::{
    ClassType, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{Bool, ProtocolObject},
};
use objc2_foundation::{NSBundle, NSError, NSObject, NSObjectProtocol, NSString, NSUUID};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions as Presentation,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound,
    UNUserNotificationCenter as Center, UNUserNotificationCenterDelegate,
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, mpsc},
    time::Duration,
};

// The center has a single weak delegate. Keep it alive across worker exits and
// correlate by a native UUID, never by a potentially reused application ID.
static DELEGATE: LazyLock<Retained<Delegate>> = LazyLock::new(|| {
    // SAFETY: The stateless NSObject subclass inherits the default initializer.
    unsafe { msg_send![Delegate::class(), new] }
});
static OBSERVERS: LazyLock<Mutex<HashMap<String, mpsc::Sender<bool>>>> =
    LazyLock::new(Mutex::default);

define_class!(
    // SAFETY: NSObject's ordinary initialization is sufficient. No ivars.
    #[unsafe(super = NSObject)]
    #[name = "PlicoNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: Both selectors match the protocol and call their completion once.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn present(
            &self,
            _: &Center,
            notification: &UNNotification,
            done: &DynBlock<dyn Fn(Presentation)>,
        ) {
            let mut options = Presentation::Banner | Presentation::List;
            if notification.request().content().sound().is_some() {
                options |= Presentation::Sound;
            }
            done.call((options,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn respond(
            &self,
            _: &Center,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let key = response.notification().request().identifier().to_string();
            // SAFETY: UserNotifications exports this immutable NSString constant.
            let activated =
                &*response.actionIdentifier() == unsafe { UNNotificationDefaultActionIdentifier };
            if let Ok(mut observers) = OBSERVERS.lock()
                && let Some(sender) = observers.remove(&key)
            {
                let _ = sender.send(activated);
            }
            done.call(());
        }
    }
);

// SAFETY: This stateless delegate only accesses synchronized Rust state and
// notification objects provided by the system on the calling thread.
unsafe impl Send for Delegate {}
unsafe impl Sync for Delegate {}

fn center(observe: bool) -> Result<Retained<Center>, String> {
    let bundle = NSBundle::mainBundle();
    if !bundle.bundlePath().to_string().ends_with(".app")
        || bundle.bundleIdentifier().is_none_or(|id| id.is_empty())
    {
        return Err("macOS notifications require an .app with a bundle identifier".into());
    }
    let center = Center::currentNotificationCenter();
    let delegate = ProtocolObject::from_ref(&**DELEGATE);
    match center.delegate() {
        None => center.setDelegate(Some(delegate)),
        Some(current) if observe && !std::ptr::eq(&*current, delegate) => {
            return Err("another notification delegate is already installed".into());
        }
        _ => {}
    }
    Ok(center)
}

fn authorize(center: &Center) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let callback = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        let result = if !error.is_null() {
            // SAFETY: The error is valid for the duration of this callback.
            Err(unsafe { &*error }.localizedDescription().to_string())
        } else if !granted.as_bool() {
            Err("macOS notification permission denied".into())
        } else {
            Ok(())
        };
        let _ = tx.send(result);
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &callback,
    );
    rx.recv_timeout(Duration::from_secs(120))
        .map_err(|e| e.to_string())?
}

fn native_request(
    key: &NSString,
    request: &NotificationRequest,
) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&request.title));
    if let Some(body) = &request.body {
        content.setBody(&NSString::from_str(body));
    }
    if !request.silent {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    UNNotificationRequest::requestWithIdentifier_content_trigger(key, &content, None)
}

fn submit(center: &Center, key: &NSString, request: &NotificationRequest) -> Result<(), String> {
    let notice = native_request(key, request);
    let (tx, rx) = mpsc::channel();
    let callback = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: A non-null error remains valid during the callback.
        let result = match unsafe { error.as_ref() } {
            Some(error) => Err(error.localizedDescription().to_string()),
            None => Ok(()),
        };
        let _ = tx.send(result);
    });
    center.addNotificationRequest_withCompletionHandler(&notice, Some(&callback));
    rx.recv_timeout(Duration::from_secs(30))
        .map_err(|e| e.to_string())?
}

fn send(request: &NotificationRequest, observe: bool) -> Result<bool, String> {
    if request.title.trim().is_empty() {
        return Err("notification title must not be empty".into());
    }
    autoreleasepool(|_| {
        let center = center(observe)?;
        authorize(&center)?;
        let key = NSUUID::UUID().UUIDString();
        if !observe {
            return submit(&center, &key, request).map(|_| false);
        }
        let (tx, rx) = mpsc::channel();
        let id = key.to_string();
        OBSERVERS
            .lock()
            .map_err(|e| e.to_string())?
            .insert(id.clone(), tx);
        let result = submit(&center, &key, request)
            .map(|_| rx.recv_timeout(Duration::from_secs(30)).unwrap_or(false));
        OBSERVERS.lock().map_err(|e| e.to_string())?.remove(&id);
        result
    })
}

pub(crate) fn show_notification(_: &str, request: NotificationRequest) -> Result<(), String> {
    send(&request, false).map(|_| ())
}

#[cfg(feature = "desktop-integration")]
pub(crate) fn observe_notification(
    _: &str,
    _: &str,
    request: &NotificationRequest,
) -> Result<bool, String> {
    send(request, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_payload_preserves_identity_text_and_silence_without_posting() {
        autoreleasepool(|_| {
            let key = NSUUID::UUID().UUIDString();
            for silent in [true, false] {
                let request = NotificationRequest {
                    title: "同步完成".into(),
                    body: Some("Documents".into()),
                    icon: None,
                    silent,
                };
                let notice = native_request(&key, &request);
                assert_eq!(notice.identifier(), key);
                let content = notice.content();
                assert_eq!(content.title().to_string(), request.title);
                assert_eq!(content.body().to_string(), "Documents");
                assert_eq!(content.sound().is_none(), silent);
            }
        });
    }
}
