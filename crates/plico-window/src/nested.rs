//! Synchronous native requests while the system owns the event loop.
//! Normal input remains queued. Only resize tracking and IME queries require
//! a reply before sendEvent / DispatchMessage can return.
use super::{Host, Key};
use plico_renderer::FrameSource;
use std::cell::Cell;

pub trait Hosts {
    fn get_host(&mut self, key: Key) -> Option<&mut dyn Host>;
}

impl<T: Host> Hosts for std::collections::HashMap<Key, T> {
    fn get_host(&mut self, key: Key) -> Option<&mut dyn Host> {
        self.get_mut(&key).map(|h| h as &mut dyn Host)
    }
}

impl<T: Host> Hosts for (Key, &mut T) {
    fn get_host(&mut self, key: Key) -> Option<&mut dyn Host> {
        (self.0 == key).then_some(self.1)
    }
}

pub enum Request<'a> {
    Tick,
    Query(u64, &'a mut dyn FnMut(&dyn FrameSource)),
}

struct Slot<'a>(&'a mut dyn FnMut(usize, Request<'_>));
thread_local! {
    static CURRENT: Cell<*mut ()> = const {Cell::new(std::ptr::null_mut())};
}

struct Restore(*mut ());
impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

pub fn during<T>(handler: &mut dyn FnMut(usize, Request<'_>), pump: impl FnOnce() -> T) -> T {
    let mut slot = Slot(handler);
    let _restore = Restore(CURRENT.replace(std::ptr::from_mut(&mut slot).cast()));
    pump()
}

fn request(id: usize, r: Request<'_>) {
    let slot = CURRENT.take();
    if slot.is_null() {
        return;
    }
    let _restore = Restore(slot);
    // SAFETY: during() pins the stack slot for this synchronous thread-local
    // scope. The guard restores it even on unwind. Taking it before invoking
    // the handler prevents any recursive access via synchronous OS callbacks.
    unsafe {
        ((*slot.cast::<Slot<'_>>()).0)(id, r);
    }
}

pub fn tick(id: usize) {
    request(id, Request::Tick)
}

pub fn query<T>(
    id: usize,
    client: u64,
    query: impl Fn(&dyn FrameSource) -> Option<T>,
) -> Option<T> {
    let mut result = None;
    request(
        id,
        Request::Query(client, &mut |source| result = query(source)),
    );
    result
}

/// Adapters resolve their native identity without exposing OS handles to
/// the shell. Close requests are deferred so the normal veto path still runs.
pub trait Tracking: super::Driver {
    fn tracking_key(&self, id: usize) -> Option<Key>;
    fn defer_close(&self, key: Key);
}

pub fn pump(
    driver: &mut dyn Tracking,
    hosts: &mut dyn Hosts,
    dispatch: impl FnOnce() -> Result<bool, snafu::Whatever>,
) -> Result<bool, snafu::Whatever> {
    let mut failure = None;
    let mut panic = None;
    let quit = during(
        &mut |id, req| {
            if failure.is_some() || panic.is_some() {
                return;
            }
            // Never unwind a user view through an Objective-C or Win32 stack.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let Some(key) = driver.tracking_key(id) else {
                    return;
                };
                let Some(host) = hosts.get_host(key) else {
                    return;
                };
                match req {
                    Request::Query(client, f) => {
                        if host
                            .native_ime_state()
                            .is_some_and(|s| s.client_id == client)
                        {
                            f(host.source());
                        }
                    }
                    Request::Tick => match driver.tick(key, host) {
                        Ok(true) => driver.defer_close(key),
                        Ok(false) => {}
                        Err(e) => failure = Some(e),
                    },
                }
            }));
            panic = result.err();
        },
        dispatch,
    );
    if let Some(panic) = panic {
        std::panic::resume_unwind(panic);
    }
    failure.map_or(quit, Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callbacks_are_scoped_and_non_reentrant() {
        let mut seen = Vec::new();
        during(
            &mut |id, _| {
                seen.push(id);
                tick(2)
            },
            || {
                tick(1);
                let _ = std::panic::catch_unwind(|| during(&mut |_, _| panic!(), || tick(3)));
                tick(4);
            },
        );
        tick(5);
        assert_eq!(seen, [1, 4]);
    }
}
