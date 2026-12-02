//! Component-scoped notifications from async services.
use crate::local::LocalKey;
use std::{
    collections::HashSet,
    sync::{Arc, Mutex, Weak},
};

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Inbox {
    wake: Option<Wake>,
    dirty: HashSet<LocalKey>,
}

#[derive(Clone, Default)]
pub(crate) struct Notifications(Arc<Mutex<Inbox>>);

pub(crate) struct Registration {
    key: LocalKey,
    inbox: Weak<Mutex<Inbox>>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        if let Some(inbox) = self.inbox.upgrade() {
            inbox.lock().unwrap().dirty.remove(&self.key);
        }
    }
}

impl Notifications {
    pub(crate) fn register(&self, key: LocalKey) -> Arc<Registration> {
        Arc::new(Registration {
            key,
            inbox: Arc::downgrade(&self.0),
        })
    }
    pub(crate) fn set_wake(&self, wake: Wake) {
        let pending = {
            let mut inbox = self.0.lock().unwrap();
            inbox.wake = Some(wake.clone());
            !inbox.dirty.is_empty()
        };
        if pending {
            wake();
        }
    }
    pub(crate) fn take(&self) -> HashSet<LocalKey> {
        // Most windows never register background components. Their normal
        // frame and input paths need no inbox lock.
        if Arc::weak_count(&self.0) == 0 {
            return HashSet::new();
        }
        std::mem::take(&mut self.0.lock().unwrap().dirty)
    }
}

/// Schedules another declaration while the component that obtained the
/// handle remains mounted. Repeated requests coalesce before the next frame.
#[derive(Clone)]
pub struct RebuildHandle {
    lifetime: Weak<Registration>,
    inbox: Weak<Mutex<Inbox>>,
    key: LocalKey,
}

impl RebuildHandle {
    pub(crate) fn new(registration: &Arc<Registration>) -> Self {
        Self {
            lifetime: Arc::downgrade(registration),
            inbox: registration.inbox.clone(),
            key: registration.key.clone(),
        }
    }

    pub fn request(&self) {
        let Some(inbox) = self.inbox.upgrade() else {
            return;
        };
        let wake = {
            let mut inbox = inbox.lock().unwrap();
            // The UI is the sole strong owner. Test under the same lock used
            // by unmount, without extending the lifetime onto this thread.
            if self.lifetime.strong_count() == 0 {
                return;
            }
            let first = inbox.dirty.is_empty();
            inbox.dirty.insert(self.key.clone());
            if first { inbox.wake.clone() } else { None }
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}
