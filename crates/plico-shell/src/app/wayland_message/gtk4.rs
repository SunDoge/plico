//! GTK 4 emits a response signal instead of providing a blocking dialog API.
use super::Object;
use std::{
    cell::Cell,
    ffi::{c_char, c_int, c_uint, c_ulong},
    ptr::{from_ref, null_mut},
};

type SignalHandler = unsafe extern "C" fn(Object, c_int, Object);
type SignalConnect = unsafe extern "C" fn(
    Object,
    *const c_char,
    SignalHandler,
    Object,
    Option<unsafe extern "C" fn(Object, Object)>,
    c_uint,
) -> c_ulong;

pub(super) struct ModalLoop {
    init_check: unsafe extern "C" fn() -> c_int,
    connect: SignalConnect,
    disconnect: unsafe extern "C" fn(Object, c_ulong),
    iterate: unsafe extern "C" fn(Object, c_int) -> c_int,
    retain: unsafe extern "C" fn(Object) -> Object,
    release: unsafe extern "C" fn(Object),
}

impl ModalLoop {
    pub(super) fn load(library: &libloading::Library) -> Result<Self, libloading::Error> {
        // SAFETY: GTK 4 and GLib C APIs, retained by the parent Gtk struct.
        unsafe {
            Ok(Self {
                init_check: *library.get(b"gtk_init_check\0")?,
                connect: *library.get(b"g_signal_connect_data\0")?,
                disconnect: *library.get(b"g_signal_handler_disconnect\0")?,
                iterate: *library.get(b"g_main_context_iteration\0")?,
                retain: *library.get(b"g_object_ref\0")?,
                release: *library.get(b"g_object_unref\0")?,
            })
        }
    }

    pub(super) unsafe fn initialize(&self) -> bool {
        unsafe { (self.init_check)() != 0 }
    }

    pub(super) unsafe fn run<T>(
        &self,
        dialog: Object,
        present: unsafe extern "C" fn(Object),
        cleanup: impl FnOnce(c_int) -> T,
    ) -> T {
        let response = Cell::new(None);
        // SAFETY: GTK objects and callbacks are on this thread. Disconnect the
        // signal before returning so GTK never keeps the stack address.
        unsafe {
            // GTK can destroy the window while emitting the delete response.
            // Keep the object valid through signal and cancellation cleanup.
            (self.retain)(dialog);
            let handler = (self.connect)(
                dialog,
                c"response".as_ptr(),
                answer,
                from_ref(&response).cast_mut().cast(),
                None,
                0,
            );
            present(dialog);
            loop {
                if let Some(code) = response.get() {
                    (self.disconnect)(dialog, handler);
                    let result = cleanup(code);
                    (self.release)(dialog);
                    return result;
                }
                (self.iterate)(null_mut(), 1);
            }
        }
    }
}

unsafe extern "C" fn answer(_: Object, code: c_int, data: Object) {
    // SAFETY: The dialog's synchronous response handler borrows this Cell.
    unsafe { (*data.cast::<Cell<Option<c_int>>>()).set(Some(code)) };
}
