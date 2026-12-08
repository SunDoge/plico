//! Coalesces async notifications before the next host frame.

use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, Ordering},
};

use plico_renderer::WakeCallback;

#[derive(Default)]
pub(crate) struct RebuildInbox(Mutex<Pending>);

#[derive(Default)]
struct Pending {
    wake: Option<WakeCallback>,
    mounts: Vec<Weak<AtomicBool>>,
    service_pending: bool,
}

impl RebuildInbox {
    pub(crate) fn set_wake(&self, wake: WakeCallback) {
        let pending = {
            let mut state = self.0.lock().unwrap();
            state.wake = Some(wake.clone());
            !state.mounts.is_empty() || state.service_pending
        };
        if pending {
            wake();
        }
    }

    pub(crate) fn service_wake(self: &Arc<Self>) -> WakeCallback {
        let inbox = Arc::downgrade(self);
        Arc::new(move || {
            let Some(inbox) = inbox.upgrade() else {
                return;
            };
            let wake = {
                let mut state = inbox.0.lock().unwrap();
                if std::mem::replace(&mut state.service_pending, true) {
                    return;
                }
                state
                    .mounts
                    .is_empty()
                    .then(|| state.wake.clone())
                    .flatten()
            };
            if let Some(wake) = wake {
                wake();
            }
        })
    }

    pub(crate) fn take(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        // Re-arm before polling the service. A completion produced during poll
        // belongs to the next wake, even when this drain returns no new snapshot.
        state.service_pending = false;
        let mut changed = false;
        for mount in state.mounts.drain(..) {
            if let Some(mount) = mount.upgrade() {
                mount.store(false, Ordering::Relaxed);
                changed = true;
            }
        }
        changed
    }
}

/// Requests a declaration from an async callback while its local state is mounted.
#[derive(Clone)]
pub struct RebuildHandle {
    inbox: Weak<RebuildInbox>,
    mount: Weak<AtomicBool>,
}

impl RebuildHandle {
    pub(crate) fn new(inbox: &Arc<RebuildInbox>, mount: &Arc<AtomicBool>) -> Self {
        Self {
            inbox: Arc::downgrade(inbox),
            mount: Arc::downgrade(mount),
        }
    }

    pub fn request(&self) {
        let Some(inbox) = self.inbox.upgrade() else {
            return;
        };
        let wake = {
            let mut state = inbox.0.lock().unwrap();
            let Some(mount) = self.mount.upgrade() else {
                return;
            };
            if mount.swap(true, Ordering::Relaxed) {
                return;
            }
            let first = state.mounts.is_empty() && !state.service_pending;
            state.mounts.push(self.mount.clone());
            first.then(|| state.wake.clone()).flatten()
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[test]
    fn service_and_local_notifications_share_one_host_wake_per_drain() {
        let inbox = Arc::new(RebuildInbox::default());
        let service = inbox.service_wake();
        let mount = Arc::new(AtomicBool::new(false));
        let local = RebuildHandle::new(&inbox, &mount);
        let count = Arc::new(AtomicUsize::new(0));
        inbox.set_wake(Arc::new({
            let count = count.clone();
            move || {
                count.fetch_add(1, Ordering::Relaxed);
            }
        }));

        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        service();
                        local.request();
                    }
                });
            }
        });
        assert_eq!(count.load(Ordering::Relaxed), 1);
        assert!(inbox.take());

        // A notification arriving during a service poll must schedule the next
        // poll, even when the current poll returns no new snapshot.
        service();
        service();
        assert_eq!(count.load(Ordering::Relaxed), 2);
        assert!(!inbox.take());
        local.request();
        service();
        assert_eq!(count.load(Ordering::Relaxed), 3);
        assert!(inbox.take());
    }
}
