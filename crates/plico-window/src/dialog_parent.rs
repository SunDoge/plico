//! Parent identifier shared by a window driver and the shell's portal requests.
use std::{
    future::poll_fn,
    sync::{Arc, Mutex, Weak},
    task::{Poll, Waker},
};

/// Parent exported by the compositor for external dialogs.
#[derive(Clone, Default)]
pub struct DialogParent(Arc<Mutex<ParentState>>);

#[derive(Default)]
struct ParentState {
    xid: Option<u32>,
    export: Export,
    exported: Waiters,
    closed: Waiters,
}

#[derive(Default)]
enum Export {
    #[default]
    Closed,
    Unexported,
    Pending,
    Ready(String),
}

type Waiter = Arc<Mutex<Waker>>;

#[derive(Default)]
// The futures own their registrations so dropping a completed dialog releases
// its waker even if the window stays open.
struct Waiters(Vec<Weak<Mutex<Waker>>>);

impl Waiters {
    fn register(&mut self, waiter: &mut Option<Waiter>, wake: &Waker) {
        if let Some(waiter) = waiter {
            waiter.lock().unwrap().clone_from(wake);
            return;
        }
        let handle = Arc::new(Mutex::new(wake.clone()));
        self.0.retain(|weak| weak.strong_count() != 0);
        self.0.push(Arc::downgrade(&handle));
        *waiter = Some(handle);
    }

    fn wake(self) {
        for waiter in self.0.into_iter().filter_map(|weak| weak.upgrade()) {
            let waker = waiter.lock().unwrap().clone();
            waker.wake();
        }
    }
}

impl DialogParent {
    /// X11 window identifiers are available before mapping. They aren't xdg-foreign tokens.
    pub fn x11(xid: u32) -> Self {
        Self(Arc::new(Mutex::new(ParentState {
            xid: Some(xid),
            export: Export::Unexported,
            ..Default::default()
        })))
    }
    pub fn xid(&self) -> Option<u32> {
        self.0.lock().unwrap().xid
    }

    /// An open parent window on a compositor without an export handle.
    pub fn unexported() -> Self {
        Self(Arc::new(Mutex::new(ParentState {
            export: Export::Unexported,
            ..Default::default()
        })))
    }

    /// The compositor was asked to export the window and has yet to reply.
    pub fn pending() -> Self {
        Self(Arc::new(Mutex::new(ParentState {
            export: Export::Pending,
            ..Default::default()
        })))
    }

    /// Resolve the export. An unavailable handle leaves the parent open.
    pub fn resolve(&self, handle: Option<String>) {
        let pending = {
            let mut state = self.0.lock().unwrap();
            if matches!(state.export, Export::Closed) {
                return;
            }
            state.export = handle.map_or(Export::Unexported, Export::Ready);
            std::mem::take(&mut state.exported)
        };
        pending.wake();
    }

    /// Invalidate the parent and wake pending dialogs.
    pub fn close(&self) {
        let wakers = {
            let mut state = self.0.lock().unwrap();
            state.export = Export::Closed;
            [
                std::mem::take(&mut state.exported),
                std::mem::take(&mut state.closed),
            ]
        };
        for wake in wakers {
            wake.wake();
        }
    }

    /// Whether this generation of the parent window has closed.
    pub fn is_closed(&self) -> bool {
        matches!(self.0.lock().unwrap().export, Export::Closed)
    }

    /// Wait until the window and its exported identifier are withdrawn.
    pub async fn closed(&self) {
        let mut waiter = None;
        poll_fn(|cx| {
            let mut state = self.0.lock().unwrap();
            if matches!(state.export, Export::Closed) {
                Poll::Ready(())
            } else {
                state.closed.register(&mut waiter, cx.waker());
                Poll::Pending
            }
        })
        .await
    }

    /// Wait for the identifier on the window's event loop.
    pub async fn handle(&self) -> Option<String> {
        let mut waiter = None;
        poll_fn(|cx| {
            let mut state = self.0.lock().unwrap();
            match &state.export {
                Export::Closed | Export::Unexported => Poll::Ready(None),
                Export::Ready(handle) => Poll::Ready(Some(handle.clone())),
                Export::Pending => {
                    state.exported.register(&mut waiter, cx.waker());
                    Poll::Pending
                }
            }
        })
        .await
    }

    /// Read the exported identifier without waiting for the compositor.
    pub fn current_handle(&self) -> Option<String> {
        match &self.0.lock().unwrap().export {
            Export::Ready(handle) => Some(handle.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        pin::pin,
        sync::atomic::{AtomicUsize, Ordering},
        task::{Context, Wake},
    };

    #[derive(Default)]
    struct WakeCount(AtomicUsize);
    impl Wake for WakeCount {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn a_missing_export_and_a_closed_window_have_different_lifetimes() {
        let parent = DialogParent::pending();
        let mut handle = pin!(parent.handle());
        let mut closed = pin!(parent.closed());
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(handle.as_mut().poll(&mut cx), Poll::Pending);

        parent.resolve(None);
        assert_eq!(handle.as_mut().poll(&mut cx), Poll::Ready(None));
        assert_eq!(closed.as_mut().poll(&mut cx), Poll::Pending);

        parent.close();
        parent.resolve(Some("late event".into()));
        assert_eq!(closed.as_mut().poll(&mut cx), Poll::Ready(()));
        assert!(parent.is_closed());
        assert_eq!(parent.current_handle(), None);
    }

    #[test]
    fn concurrent_dialogs_each_wake_on_export_and_close() {
        let parent = DialogParent::pending();
        let counts = [
            Arc::new(WakeCount::default()),
            Arc::new(WakeCount::default()),
        ];
        let wakers = counts.clone().map(Waker::from);
        let mut handles = [Box::pin(parent.handle()), Box::pin(parent.handle())];
        for (handle, waker) in handles.iter_mut().zip(&wakers) {
            assert!(
                handle
                    .as_mut()
                    .poll(&mut Context::from_waker(waker))
                    .is_pending()
            );
        }
        parent.resolve(Some("wayland-test".into()));
        for (handle, waker) in handles.iter_mut().zip(&wakers) {
            assert_eq!(
                handle.as_mut().poll(&mut Context::from_waker(waker)),
                Poll::Ready(Some("wayland-test".into())),
            );
        }
        assert_eq!(
            counts
                .each_ref()
                .map(|count| count.0.load(Ordering::Relaxed)),
            [1, 1]
        );

        let mut closures = [Box::pin(parent.closed()), Box::pin(parent.closed())];
        for (close, waker) in closures.iter_mut().zip(&wakers) {
            assert!(
                close
                    .as_mut()
                    .poll(&mut Context::from_waker(waker))
                    .is_pending()
            );
        }
        parent.close();
        assert_eq!(
            counts
                .each_ref()
                .map(|count| count.0.load(Ordering::Relaxed)),
            [2, 2]
        );
    }
}
