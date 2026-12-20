//! X11 lazy clipboard writes, following MyGO clipboard.go and internal/linux/clipboard.go
//! at 2b2ff53d (MIT). GTK handles target negotiation, incremental transfers and ownership loss.
use super::{ExtensionContext, ShellExtension, gtk_thread};
use plico_renderer::{WakeCallback, transfer::Data};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
};
mod native;

/// Errors returned before a clipboard write has acquired ownership.
#[derive(Debug, snafu::Snafu)]
pub enum WriteError {
    /// The supplied data includes a process-local drag session.
    #[snafu(display("a process-local drag session cannot be copied"))]
    LocalSession,
    /// The event-loop extension has not started or has stopped.
    #[snafu(display("clipboard event loop is not running"))]
    Inactive,
    /// The system clipboard could not accept the operation.
    #[snafu(display("X11 clipboard: {message}"))]
    Native {
        /// Diagnostic from the native host.
        message: String,
    },
}

/// Native clipboard writer. Install the accompanying extension in `EventLoopOptions::extensions`.
/// Clones share a process-level service across windows.
#[derive(Clone)]
pub struct X11Clipboard(Rc<RefCell<State>>);

struct State {
    wake: Option<WakeCallback>,
    released: mpsc::Sender<u64>,
    events: mpsc::Receiver<u64>,
    callbacks: BTreeMap<u64, Box<dyn FnOnce()>>,
    next: u64,
    current: Option<Arc<Mutex<Option<Data>>>>,
}

struct Extension(X11Clipboard);

impl X11Clipboard {
    /// Create a writer and the native loop integration that delivers its release callbacks.
    pub fn new() -> (Self, impl ShellExtension) {
        let (released, events) = mpsc::channel();
        let handle = Self(Rc::new(RefCell::new(State {
            wake: None,
            released,
            events,
            callbacks: BTreeMap::new(),
            next: 0,
            current: None,
        })));
        (handle.clone(), Extension(handle))
    }

    /// Advertise a fresh snapshot without running its providers. GTK executes a provider on its
    /// native thread when a receiver requests the format. After a successful write, `on_release`
    /// runs exactly once on the Plico event-loop thread and may issue another write.
    /// Empty data relinquishes this process's X11 clipboard ownership.
    pub fn write(
        &self,
        data: &Data,
        on_release: impl FnOnce() + 'static,
    ) -> Result<(), WriteError> {
        let formats = data.formats();
        if formats.contains(&"application/x-mygo-drag-session") {
            return Err(WriteError::LocalSession);
        }
        let mut state = self.0.borrow_mut();
        let wake = state.wake.clone().ok_or(WriteError::Inactive)?;
        state.next += 1;
        let id = state.next;
        if formats.is_empty() {
            match super::clipboard::clear_x11_transfer() {
                crate::EffectResult::Unit => {}
                crate::EffectResult::Error { message, .. } => {
                    return Err(WriteError::Native { message });
                }
                _ => unreachable!(),
            }
            state.callbacks.insert(id, Box::new(on_release));
            let _ = state.released.send(id);
            wake();
            return Ok(());
        }
        let snapshot = Arc::new(Mutex::new(Some(data.snapshot())));
        native::write(snapshot.clone(), id, state.released.clone(), wake)
            .map_err(|message| WriteError::Native { message })?;
        state.current = Some(snapshot);
        state.callbacks.insert(id, Box::new(on_release));
        Ok(())
    }

    fn drain(&self) {
        loop {
            let callback = {
                let mut state = self.0.borrow_mut();
                let Ok(id) = state.events.try_recv() else {
                    break;
                };
                state.callbacks.remove(&id)
            };
            if let Some(callback) = callback {
                callback();
            }
        }
    }

    fn stop(&self) {
        let current = {
            let mut state = self.0.borrow_mut();
            if state.wake.take().is_none() {
                return;
            }
            state.current.take()
        };
        if let Some(current) = current {
            native::relinquish(current);
        }
        let remaining = std::mem::take(&mut self.0.borrow_mut().callbacks);
        for callback in remaining.into_values() {
            callback();
        }
    }
}

impl ShellExtension for Extension {
    fn initialize(&mut self, wake: WakeCallback) -> Result<(), String> {
        #[cfg(feature = "wayland")]
        if super::native::wayland_session() {
            return Err("X11 clipboard requires an X11 session".into());
        }
        gtk_thread::call(|| ())?;
        self.0.0.borrow_mut().wake = Some(wake);
        Ok(())
    }
    fn poll(&mut self, _: &mut ExtensionContext<'_>) {
        self.0.drain();
    }
    fn shutdown(&mut self, _: &mut ExtensionContext<'_>) {
        self.0.stop();
    }
}

impl Drop for Extension {
    fn drop(&mut self) {
        self.0.stop();
    }
}

#[cfg(test)]
mod tests;
