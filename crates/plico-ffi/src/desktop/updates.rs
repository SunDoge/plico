//! A latest-view mailbox for each running native window.
use crate::view::Node;
use plico_renderer::WakeCallback;
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

static WINDOWS: LazyLock<Mutex<HashMap<usize, Arc<Mutex<Pending>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

#[derive(Default)]
struct Pending {
    view: Option<Node>,
    wake: Option<WakeCallback>,
}

pub(super) struct WindowUpdates {
    id: usize,
    pending: Arc<Mutex<Pending>>,
}

impl WindowUpdates {
    pub(super) fn register() -> Option<Self> {
        let id = NEXT_ID
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .ok()?;
        let pending = Arc::new(Mutex::new(Pending::default()));
        WINDOWS.lock().unwrap().insert(id, pending.clone());
        Some(Self { id, pending })
    }

    pub(super) fn id(&self) -> usize {
        self.id
    }

    pub(super) fn take(&self) -> Option<Node> {
        self.pending.lock().unwrap().view.take()
    }

    pub(super) fn set_wake(&self, callback: WakeCallback) {
        let pending = {
            let mut state = self.pending.lock().unwrap();
            state.wake = Some(callback.clone());
            state.view.is_some()
        };
        if pending {
            callback();
        }
    }

    pub(super) fn submit(id: usize, view: Node) -> bool {
        let wake = {
            let windows = WINDOWS.lock().unwrap();
            let Some(window) = windows.get(&id) else {
                return false;
            };
            let mut state = window.lock().unwrap();
            let first_pending = state.view.replace(view).is_none();
            first_pending.then(|| state.wake.clone()).flatten()
        };
        if let Some(wake) = wake {
            wake();
        }
        true
    }
}

impl Drop for WindowUpdates {
    fn drop(&mut self) {
        WINDOWS.lock().unwrap().remove(&self.id);
    }
}
