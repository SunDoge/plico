//! rusqlite's safe busy handler accepts a function pointer without state.
//! Scoped registration lets each operation supply its own clock and cancellation.
use rusqlite::{Connection, ffi};
use std::{
    ffi::{c_int, c_void},
    time::{Duration, Instant},
};

struct State<F> {
    start: Option<Instant>,
    timeout: Duration,
    interrupted: F,
}
pub(super) struct Handler<'a, F> {
    conn: &'a Connection,
    _state: Box<State<F>>,
}

impl<'a, F: Fn() -> bool> Handler<'a, F> {
    pub fn install(
        conn: &'a Connection,
        timeout: Duration,
        interrupted: F,
    ) -> rusqlite::Result<Self> {
        let mut state = Box::new(State {
            start: None,
            timeout,
            interrupted,
        });
        // This connection is exclusively leased by Database. The boxed state
        // stays stable until Drop unregisters the callback before deallocation.
        let rc = unsafe {
            ffi::sqlite3_busy_handler(conn.handle(), Some(busy::<F>), (&raw mut *state).cast())
        };
        if rc != ffi::SQLITE_OK {
            return Err(rusqlite::Error::SqliteFailure(ffi::Error::new(rc), None));
        }
        Ok(Self {
            conn,
            _state: state,
        })
    }
}

unsafe extern "C" fn busy<F: Fn() -> bool>(ctx: *mut c_void, count: c_int) -> c_int {
    // SQLite calls synchronously on the leased connection's operation thread.
    let state = unsafe { &mut *ctx.cast::<State<F>>() };
    if (state.interrupted)() {
        return 0;
    }
    if count == 0 {
        state.start = Some(Instant::now());
    }
    let remaining = state
        .timeout
        .saturating_sub(state.start.get_or_insert_with(Instant::now).elapsed());
    if remaining.is_zero() {
        return 0;
    }
    std::thread::sleep(remaining.min(Duration::from_millis(5)));
    c_int::from(!(state.interrupted)())
}
impl<F> Drop for Handler<'_, F> {
    fn drop(&mut self) {
        unsafe {
            ffi::sqlite3_busy_handler(self.conn.handle(), None, std::ptr::null_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_lock_wait_observes_cancellation_before_long_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("busy.db");
        let first = Connection::open(&path).unwrap();
        first
            .execute_batch("CREATE TABLE items(n); BEGIN IMMEDIATE")
            .unwrap();
        let second = Connection::open(&path).unwrap();
        let polls = std::cell::Cell::new(0);
        let _handler = Handler::install(&second, Duration::from_secs(30), || {
            polls.set(polls.get() + 1);
            polls.get() >= 3
        })
        .unwrap();
        let start = Instant::now();
        let err = second
            .execute("INSERT INTO items VALUES(1)", [])
            .unwrap_err();
        assert_eq!(
            err.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy)
        );
        assert!(polls.get() >= 3 && start.elapsed() < Duration::from_secs(5));
    }
}
