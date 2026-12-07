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
}

impl RebuildInbox {
    pub(crate) fn set_wake(&self, wake: WakeCallback) {
        let pending = {
            let mut state = self.0.lock().unwrap();
            state.wake = Some(wake.clone());
            !state.mounts.is_empty()
        };
        if pending {
            wake();
        }
    }

    pub(crate) fn take(&self) -> bool {
        let mut state = self.0.lock().unwrap();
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
            let first = state.mounts.is_empty();
            state.mounts.push(self.mount.clone());
            first.then(|| state.wake.clone()).flatten()
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}
