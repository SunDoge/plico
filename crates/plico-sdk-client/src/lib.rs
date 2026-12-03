//! Rust client for one window in a precompiled native Plico SDK.

use snafu::{ResultExt, Snafu, ensure};
use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

const ABI_VERSION: usize = 3;
type Action = extern "C" fn(usize, usize);
type Run = unsafe extern "C" fn(*const u8, usize, Option<Action>) -> isize;
type Update = unsafe extern "C" fn(usize, *const u8, usize) -> isize;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Could not load {}: {source}", path.display()))]
    Load {
        path: std::path::PathBuf,
        source: libloading::Error,
    },
    #[snafu(display("Plico SDK ABI {actual} does not match required ABI {ABI_VERSION}"))]
    Abi { actual: usize },
    #[snafu(display("A Plico SDK window is already running on this thread"))]
    Busy,
    #[snafu(display("Plico could not {operation}: status {status}"))]
    Status {
        operation: &'static str,
        status: isize,
    },
    #[snafu(display("The SDK action handler panicked"))]
    HandlerPanic,
}

pub struct Desktop {
    run: Run,
    update: Update,
    // Function pointers are used only while this handle owns the library.
    _library: libloading::Library,
}

struct Window {
    update: Update,
    handler: Box<dyn FnMut(u32) -> Option<String>>,
    error: Option<Error>,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

impl Desktop {
    /// Load the shared library in an extracted Linux desktop SDK.
    ///
    /// # Safety
    /// The caller must trust the library at this path to implement Plico's C ABI.
    pub unsafe fn load(sdk_directory: &Path) -> Result<Self, Error> {
        let path = sdk_directory.join("lib/libplico.so");
        let library =
            unsafe { libloading::Library::new(&path) }.context(LoadSnafu { path: &path })?;
        let version =
            unsafe { library.get::<unsafe extern "C" fn() -> usize>(b"plico_abi_version") }
                .context(LoadSnafu { path: &path })?;
        let actual = unsafe { version() };
        ensure!(actual == ABI_VERSION, AbiSnafu { actual });
        let run =
            *unsafe { library.get::<Run>(b"plico_run") }.context(LoadSnafu { path: &path })?;
        let update = *unsafe { library.get::<Update>(b"plico_update_view") }
            .context(LoadSnafu { path: &path })?;
        Ok(Self {
            run,
            update,
            _library: library,
        })
    }

    /// Run a window on the platform's UI thread until it closes. Return a new
    /// view declaration from the action handler to replace the visible view.
    pub fn run(
        &self,
        declaration: &str,
        handler: impl FnMut(u32) -> Option<String> + 'static,
    ) -> Result<(), Error> {
        WINDOW.with_borrow_mut(|slot| {
            ensure!(slot.is_none(), BusySnafu);
            *slot = Some(Window {
                update: self.update,
                handler: Box::new(handler),
                error: None,
            });
            Ok(())
        })?;
        // The SDK copies the initial declaration and calls the handler on this thread.
        let status = unsafe { (self.run)(declaration.as_ptr(), declaration.len(), Some(action)) };
        if let Some(error) = WINDOW
            .with_borrow_mut(Option::take)
            .and_then(|window| window.error)
        {
            return Err(error);
        }
        ensure!(
            status == 0,
            StatusSnafu {
                operation: "run the window",
                status
            }
        );
        Ok(())
    }
}

extern "C" fn action(id: usize, action: usize) {
    if action == 0 {
        return;
    }
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        WINDOW.with_borrow_mut(|slot| {
            let Some(window) = slot.as_mut() else { return };
            if window.error.is_some() {
                return;
            }
            if let Some(view) = (window.handler)(action as u32) {
                // The SDK decodes the view synchronously before this buffer is dropped.
                let status = unsafe { (window.update)(id, view.as_ptr(), view.len()) };
                if status != 0 {
                    window.error = Some(Error::Status {
                        operation: "update the view",
                        status,
                    });
                }
            }
        });
    }));
    if outcome.is_err() {
        WINDOW.with_borrow_mut(|slot| {
            if let Some(window) = slot.as_mut() {
                window.error = Some(Error::HandlerPanic);
            }
        });
    }
}
