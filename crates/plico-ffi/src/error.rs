//! All fallible C entry points share the same error and panic boundary.
use snafu::Snafu;
use std::{
    cell::RefCell,
    ffi::{CString, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("{reason}"))]
    Argument { reason: &'static str },
    #[snafu(display("{kind} {index}: {reason}"))]
    Invalid {
        kind: &'static str,
        index: usize,
        reason: &'static str,
    },
    #[snafu(display("unknown handle, wrong owner, or wrong thread"))]
    Closed,
    #[snafu(display("resource is busy or the event loop is already running"))]
    Busy,
    #[snafu(display("output buffer requires {required} elements"))]
    Capacity { required: usize },
    #[snafu(display("{message}"))]
    Host { message: String },
}

impl Error {
    fn status(&self) -> i32 {
        match self {
            Self::Argument { .. } => 1,
            Self::Invalid { .. } => 2,
            Self::Closed => 3,
            Self::Busy => 4,
            Self::Capacity { .. } => 5,
            Self::Host { .. } => 6,
        }
    }
}

pub fn argument(reason: &'static str) -> Error {
    Error::Argument { reason }
}

pub fn host(message: impl std::fmt::Display) -> Error {
    Error::Host {
        message: message.to_string(),
    }
}

#[derive(Default)]
struct Diagnostic {
    sequence: u64,
    status: i32,
    message: CString,
}

thread_local! {
    static LAST_ERROR: RefCell<Diagnostic> = RefCell::default();
}

fn record(status: i32, message: CString) -> i32 {
    let _ = LAST_ERROR.try_with(|slot| {
        let mut diag = slot.borrow_mut();
        diag.sequence = diag.sequence.wrapping_add(1);
        diag.status = status;
        diag.message = message;
    });
    status
}

// Keep the reason when a window callback forwards a nested C API failure.
// Ignore old diagnostics left by unrelated calls on the event thread.
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub fn frame_callback(call: impl FnOnce() -> i32) -> std::result::Result<(), String> {
    let before = LAST_ERROR.with(|slot| slot.borrow().sequence);
    let status = call();
    if status == 0 {
        return Ok(());
    }
    let mut reason = format!("C frame callback returned {status}");
    LAST_ERROR.with(|slot| {
        let diag = slot.borrow();
        if before != diag.sequence && status == diag.status {
            reason.push_str(" (");
            reason.push_str(&diag.message.to_string_lossy());
            reason.push(')');
        }
    });
    Err(reason)
}

/// A borrowed UTF-8 C string, valid until this thread's next failure or exit.
#[unsafe(no_mangle)]
pub extern "C" fn plico_last_error() -> *const c_char {
    LAST_ERROR
        .try_with(|slot| slot.borrow().message.as_ptr())
        .unwrap_or(c"".as_ptr())
}

pub fn boundary(call: impl FnOnce() -> Result<()>) -> i32 {
    match catch_unwind(AssertUnwindSafe(|| match call() {
        Ok(()) => 0,
        Err(error) => {
            let message = CString::new(error.to_string().replace('\0', "�")).unwrap_or_default();
            record(error.status(), message)
        }
    })) {
        Ok(status) => status,
        Err(payload) => {
            // Even a foreign panic payload with a panicking destructor cannot
            // unwind a second time across the C boundary.
            std::mem::forget(payload);
            record(7, c"internal Plico panic".into())
        }
    }
}
