use super::{Emit, SessionEvent};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_app_kit::{NSWorkspace, NSWorkspaceWillSleepNotification};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSNotificationCenter,
    NSNotificationSuspensionBehavior, NSObject, NSObjectProtocol, NSString,
};

define_class!(
    // SAFETY: NSObject can be subclassed without additional invariants. The
    // observers are installed and removed on the AppKit thread.
    #[unsafe(super = NSObject)]
    #[name = "PlicoDesktopSessionObserver"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Emit]
    struct Observer;

    unsafe impl NSObjectProtocol for Observer {}

    impl Observer {
        #[unsafe(method(plicoScreenLocked:))]
        fn screen_locked(&self, _: &NSNotification) {
            (self.ivars())(SessionEvent::ScreenLocked);
        }

        #[unsafe(method(plicoSystemSuspending:))]
        fn system_suspending(&self, _: &NSNotification) {
            (self.ivars())(SessionEvent::Suspending);
        }
    }
);

pub(super) fn idle() -> Option<std::time::Duration> {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
    let seconds = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::CombinedSessionState,
        CGEventType(u32::MAX),
    );
    std::time::Duration::try_from_secs_f64(seconds).ok()
}

pub(in crate::desktop) struct Monitor {
    observer: Retained<Observer>,
    workspace: Retained<NSNotificationCenter>,
    distributed: Retained<NSDistributedNotificationCenter>,
}

impl Monitor {
    pub(in crate::desktop) fn start(emit: Emit) -> Result<Self, String> {
        let mtm = MainThreadMarker::new().ok_or("session observer requires the AppKit thread")?;
        let observer = Observer::alloc(mtm).set_ivars(emit);
        // SAFETY: Observer's NSObject superclass has the ordinary init contract.
        let observer: Retained<Observer> = unsafe { msg_send![super(observer), init] };
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        let distributed = NSDistributedNotificationCenter::defaultCenter();
        let lock_name = NSString::from_str("com.apple.screenIsLocked");
        // SAFETY: Both selectors accept exactly one notification argument. The
        // observer is retained until explicitly removed from both centers.
        unsafe {
            workspace.addObserver_selector_name_object(
                &observer,
                sel!(plicoSystemSuspending:),
                Some(NSWorkspaceWillSleepNotification),
                None,
            );
            distributed.addObserver_selector_name_object_suspensionBehavior(
                &observer,
                sel!(plicoScreenLocked:),
                Some(&lock_name),
                None,
                NSNotificationSuspensionBehavior::DeliverImmediately,
            );
        }
        Ok(Self {
            observer,
            workspace,
            distributed,
        })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // SAFETY: The retained observer belongs to both centers.
        unsafe {
            self.workspace.removeObserver(&self.observer);
            self.distributed.removeObserver(&self.observer);
        }
    }
}
