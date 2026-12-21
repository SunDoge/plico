//! Load GTK only for native Wayland dialogs that need it.
mod file;

#[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
mod gtk4;

use super::native::dialog::Queue;
use crate::system::Dialog as Content;
use crate::{
    EffectResult, MessageDialogButtons as Buttons, MessageDialogLevel, MessageDialogRequest,
    system::failed,
};
use futures_util::future::{Either, select};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_uint, c_ulong, c_void},
    io::{self, Read},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::OnceLock,
};

type Object = *mut c_void;
type Response = unsafe extern "C" fn(Object, c_int);
#[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
type InitGtk3 = unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char) -> c_int;

enum DialogLoop {
    Gtk3 {
        run: unsafe extern "C" fn(Object) -> c_int,
        #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
        init: InitGtk3,
    },
    #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
    Gtk4(gtk4::ModalLoop),
}

// GtkResponseType, GtkDialogFlags, GtkMessageType and GIOCondition.
const OK: c_int = -5;
const CANCEL: c_int = -6;
const YES: c_int = -8;
const NO: c_int = -9;
const DELETE_EVENT: c_int = -4;
const MODAL: c_int = 1;
const G_IO_HUP: c_uint = 16;
const ACCEPT: c_int = -3;

struct Gtk {
    #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
    set_backends: unsafe extern "C" fn(*const c_char),
    message: unsafe extern "C" fn(Object, c_int, c_int, c_int, *const c_char, ...) -> Object,
    set_title: unsafe extern "C" fn(Object, *const c_char),
    add_button: unsafe extern "C" fn(Object, *const c_char, c_int) -> Object,
    set_default_response: Response,
    realize: unsafe extern "C" fn(Object),
    get_window: unsafe extern "C" fn(Object) -> Object,
    wayland_window_type: unsafe extern "C" fn() -> c_ulong,
    is_a: unsafe extern "C" fn(Object, c_ulong) -> c_int,
    set_parent: unsafe extern "C" fn(Object, *const c_char) -> c_int,
    present: unsafe extern "C" fn(Object),
    event_loop: DialogLoop,
    respond: Response,
    destroy: unsafe extern "C" fn(Object),
    add_fd: unsafe extern "C" fn(
        c_int,
        c_uint,
        unsafe extern "C" fn(c_int, c_uint, Object) -> c_int,
        Object,
    ) -> c_uint,
    remove_source: unsafe extern "C" fn(c_uint) -> c_int,
    library: libloading::Library,
}

impl Gtk {
    // The caller owns this GTK widget on the current thread.
    unsafe fn bind_parent(&self, widget: Object, handle: &CStr) -> bool {
        // SAFETY: The widget and loaded toolkit are live during this call.
        unsafe {
            (self.realize)(widget);
            let window = (self.get_window)(widget);
            !window.is_null()
                && (self.is_a)(window, (self.wayland_window_type)()) != 0
                && (self.set_parent)(window, handle.as_ptr()) != 0
        }
    }

    fn load() -> Result<Self, libloading::Error> {
        // GTK major versions cannot coexist in one process. The legacy
        // WebView and clipboard features already use GTK 3.
        #[cfg(any(feature = "linux-webview", feature = "x11-clipboard"))]
        {
            Self::load_version("libgtk-3.so.0", false)
        }
        #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
        {
            let process = libloading::os::unix::Library::this();
            // SAFETY: only check for symbols, without invoking either function.
            let (gtk3_loaded, gtk4_loaded) = unsafe {
                (
                    process
                        .get::<unsafe extern "C" fn(Object) -> c_int>(b"gtk_dialog_run\0")
                        .is_ok(),
                    process
                        .get::<unsafe extern "C" fn(Object)>(b"gtk_window_destroy\0")
                        .is_ok(),
                )
            };
            if gtk3_loaded {
                return Self::load_version("libgtk-3.so.0", false);
            }
            let gtk4 = Self::load_version("libgtk-4.so.1", true);
            if gtk4_loaded {
                return gtk4;
            }
            gtk4.or_else(|_| Self::load_version("libgtk-3.so.0", false))
        }
    }

    fn load_version(soname: &str, is_gtk4: bool) -> Result<Self, libloading::Error> {
        // SAFETY: names and signatures are the GTK, GDK and GLib C APIs.
        // Keep the library and its dependencies alive for every stored symbol.
        unsafe {
            let library = libloading::Library::new(soname)?;
            macro_rules! symbol {
                ($name:literal) => {
                    *library.get(concat!($name, "\0").as_bytes())?
                };
                ($gtk3:literal, $gtk4:literal) => {
                    if is_gtk4 {
                        symbol!($gtk4)
                    } else {
                        symbol!($gtk3)
                    }
                };
            }
            let event_loop = {
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                if is_gtk4 {
                    DialogLoop::Gtk4(gtk4::ModalLoop::load(&library)?)
                } else {
                    DialogLoop::Gtk3 {
                        run: symbol!("gtk_dialog_run"),
                        init: symbol!("gtk_init_check"),
                    }
                }
                #[cfg(any(feature = "linux-webview", feature = "x11-clipboard"))]
                DialogLoop::Gtk3 {
                    run: symbol!("gtk_dialog_run"),
                }
            };
            Ok(Self {
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                set_backends: symbol!("gdk_set_allowed_backends"),
                message: symbol!("gtk_message_dialog_new"),
                set_title: symbol!("gtk_window_set_title"),
                add_button: symbol!("gtk_dialog_add_button"),
                set_default_response: symbol!("gtk_dialog_set_default_response"),
                realize: symbol!("gtk_widget_realize"),
                get_window: symbol!("gtk_widget_get_window", "gtk_native_get_surface"),
                wayland_window_type: symbol!(
                    "gdk_wayland_window_get_type",
                    "gdk_wayland_toplevel_get_type"
                ),
                is_a: symbol!("g_type_check_instance_is_a"),
                set_parent: symbol!(
                    "gdk_wayland_window_set_transient_for_exported",
                    "gdk_wayland_toplevel_set_transient_for_exported"
                ),
                present: symbol!("gtk_window_present"),
                event_loop,
                respond: symbol!("gtk_dialog_response"),
                destroy: symbol!("gtk_widget_destroy", "gtk_window_destroy"),
                add_fd: symbol!("g_unix_fd_add"),
                remove_source: symbol!("g_source_remove"),
                library,
            })
        }
    }

    #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
    fn initialize(&self) -> bool {
        // SAFETY: Called once, on the GTK owner thread before creating objects.
        unsafe {
            (self.set_backends)(c"wayland".as_ptr());
            match &self.event_loop {
                DialogLoop::Gtk3 { init, .. } => {
                    (init)(std::ptr::null_mut(), std::ptr::null_mut()) != 0
                }
                DialogLoop::Gtk4(event_loop) => event_loop.initialize(),
            }
        }
    }
}

fn toolkit() -> Result<&'static Gtk, String> {
    static GTK: OnceLock<Result<Gtk, String>> = OnceLock::new();
    GTK.get_or_init(|| Gtk::load().map_err(|error| error.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(feature = "linux-webview")]
pub(super) fn bind_gtk_window(
    dialog: &impl gtk::prelude::IsA<gtk::Window>,
    parent: Option<&plico_window::DialogParent>,
) {
    let Some(handle) = parent.and_then(plico_window::DialogParent::current_handle) else {
        return;
    };
    let result = CString::new(handle)
        .map_err(|error| error.to_string())
        .and_then(|handle| {
            let gtk = toolkit()?;
            // SAFETY: The GTK owner invokes this while configuring a live dialog.
            unsafe { gtk.bind_parent(dialog.as_ptr().cast(), &handle) }
                .then_some(())
                .ok_or_else(|| "compositor parent could not be imported".into())
        });
    if let Err(error) = result {
        tracing::warn!(%error, "could not parent the Wayland WebView dialog");
    }
}

#[cfg(any(feature = "linux-webview", feature = "x11-clipboard"))]
fn submit(job: impl FnOnce(&'static Gtk) + Send + 'static) -> Result<(), String> {
    let gtk = toolkit()?;
    super::gtk_thread::submit(move || job(gtk))
}

#[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
fn submit(job: impl FnOnce(&'static Gtk) + Send + 'static) -> Result<(), String> {
    use std::sync::mpsc;
    type Job = Box<dyn FnOnce(&'static Gtk) + Send>;
    static QUEUE: OnceLock<Result<mpsc::Sender<Job>, String>> = OnceLock::new();
    QUEUE
        .get_or_init(|| {
            let gtk = toolkit()?;
            let (queue, jobs) = mpsc::channel::<Job>();
            let (ready, started) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("plico-gtk-dialog".into())
                .spawn(move || {
                    // SAFETY: this thread owns GTK for the lifetime of the process.
                    let initialized = gtk.initialize();
                    let _ = ready.send(initialized);
                    if initialized {
                        for job in jobs {
                            job(gtk);
                        }
                    }
                })
                .map_err(|error| error.to_string())?;
            if started.recv().unwrap_or(false) {
                Ok(queue)
            } else {
                Err("GTK could not open the Wayland display".into())
            }
        })
        .as_ref()
        .map_err(Clone::clone)?
        .send(Box::new(job))
        .map_err(|_| "GTK dialog thread stopped".into())
}

pub(super) async fn show(
    parent: plico_window::DialogParent,
    request: Content,
    fallback: Queue,
) -> EffectResult {
    let cancel: fn() -> EffectResult = match &request {
        Content::Message(_) => cancelled,
        Content::Files(_files) => {
            #[cfg(feature = "linux-dbus")]
            if let Some(result) = _files.try_portal(&parent).await {
                return result;
            }
            || EffectResult::DialogPaths(None)
        }
    };
    if parent.xid().is_none()
        && let Some(result) = try_gtk(&parent, &request, cancel).await
    {
        return result;
    }
    if parent.is_closed() {
        return cancel();
    }
    match select(fallback.enqueue(request), std::pin::pin!(parent.closed())).await {
        Either::Left((Ok(result), _)) => result,
        _ => cancel(),
    }
}

/// Only GTK startup or missing chooser APIs should trigger a second backend.
async fn try_gtk(
    parent: &plico_window::DialogParent,
    request: &Content,
    cancel: fn() -> EffectResult,
) -> Option<EffectResult> {
    let handle = parent.handle().await;
    if parent.is_closed() {
        return Some(cancel());
    }
    let (_keep_open, mut socket) = match UnixStream::pair() {
        Ok(pair) => pair,
        Err(error) => return Some(failed(error)),
    };
    let (reply, result) = tokio::sync::oneshot::channel();
    let owner = parent.clone();
    let native = request.clone();
    let submitted = submit(move |gtk| {
        // A queued job may outlive either its parent or the awaiting future.
        // Check both before constructing or mapping any GTK widget.
        if owner.is_closed() {
            return;
        }
        let answer = match waiting_for_cancel(&mut socket) {
            Ok(false) => return,
            Err(error) => Ok(failed(error)),
            Ok(true) => match native {
                Content::Message(message) => Ok(present(gtk, handle, message, socket)),
                Content::Files(files) => file::present_file(gtk, handle, files, socket),
            },
        };
        let _ = reply.send(answer);
    });
    let error = match submitted {
        Err(error) => error,
        Ok(()) => match select(result, std::pin::pin!(parent.closed())).await {
            Either::Left((Ok(Ok(result)), _)) => return Some(result),
            Either::Left((Ok(Err(error)), _)) => error.to_string(),
            _ => return Some(cancel()),
        },
    };
    tracing::debug!(%error, "using Plico Wayland dialog");
    None
}

struct CancelSource {
    dialog: Object,
    respond: Response,
}
unsafe extern "C" fn cancel_dialog(_: c_int, _: c_uint, data: Object) -> c_int {
    // SAFETY: the source borrows this stack record until the nested GTK loop
    // returns. It is removed before the record or dialog can be destroyed.
    let source = unsafe { &*data.cast::<CancelSource>() };
    unsafe { (source.respond)(source.dialog, CANCEL) };
    1
}

fn present(
    gtk: &Gtk,
    handle: Option<String>,
    request: MessageDialogRequest,
    cancel: UnixStream,
) -> EffectResult {
    let Ok(handle) = handle.map(CString::new).transpose() else {
        return cancelled();
    };
    let text = c_string(&request.message);
    let title = request
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(c_string);
    let severity = match request.level {
        MessageDialogLevel::Info => 0,
        MessageDialogLevel::Warning => 1,
        MessageDialogLevel::Error => 3,
    };
    let buttons: &[(&CStr, c_int)] = match request.buttons {
        Buttons::Ok => &[(c"_OK", OK)],
        Buttons::OkCancel => &[(c"_Cancel", CANCEL), (c"_OK", OK)],
        Buttons::YesNo => &[(c"_No", NO), (c"_Yes", YES)],
        Buttons::YesNoCancel => &[(c"_Cancel", CANCEL), (c"_No", NO), (c"_Yes", YES)],
    };
    // SAFETY: GTK widgets and the nested loop are owned by this thread. The
    // format is fixed and every string passed to GTK is NUL terminated.
    unsafe {
        let dialog = (gtk.message)(
            std::ptr::null_mut(),
            MODAL,
            severity,
            0,
            c"%s".as_ptr(),
            text.as_ptr(),
        );
        if let Some(title) = title {
            (gtk.set_title)(dialog, title.as_ptr());
        }
        for &(label, code) in buttons {
            (gtk.add_button)(dialog, label.as_ptr(), code);
        }
        (gtk.set_default_response)(dialog, buttons.last().unwrap().1);
        gtk.run_dialog(dialog, handle.as_deref(), &cancel, |response| {
            EffectResult::DialogMessage(
                match response {
                    OK => "ok",
                    YES => "yes",
                    NO => "no",
                    DELETE_EVENT if request.buttons == Buttons::YesNo => "no",
                    _ => "cancel",
                }
                .into(),
            )
        })
    }
}

impl Gtk {
    // The caller owns this dialog on the GTK thread. The callback can read
    // its response before the widgets and cancellation watch are destroyed.
    unsafe fn run_dialog(
        &self,
        dialog: Object,
        handle: Option<&CStr>,
        cancel: &UnixStream,
        answer: impl FnOnce(c_int) -> EffectResult,
    ) -> EffectResult {
        unsafe {
            if let Some(handle) = handle
                && !self.bind_parent(dialog, handle)
            {
                (self.destroy)(dialog);
                return failed("could not bind the dialog to its Wayland parent");
            }
            let mut cancellation = CancelSource {
                dialog,
                respond: self.respond,
            };
            let source = (self.add_fd)(
                cancel.as_raw_fd(),
                G_IO_HUP,
                cancel_dialog,
                (&mut cancellation as *mut CancelSource).cast(),
            );
            let cleanup = |response| {
                (self.remove_source)(source);
                let result = answer(response);
                (self.destroy)(dialog);
                result
            };
            match &self.event_loop {
                DialogLoop::Gtk3 { run, .. } => {
                    (self.present)(dialog);
                    let response = run(dialog);
                    cleanup(response)
                }
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                DialogLoop::Gtk4(event_loop) => event_loop.run(dialog, self.present, cleanup),
            }
        }
    }
}

fn c_string(text: &str) -> CString {
    CString::new(text.replace('\0', "�")).expect("interior NUL bytes were removed")
}

// Nothing writes to the cancellation socket. EOF means the waiting future
// dropped its end.
fn waiting_for_cancel(cancel: &mut UnixStream) -> io::Result<bool> {
    cancel.set_nonblocking(true)?;
    loop {
        match cancel.read(&mut [0]) {
            Ok(_) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(true),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

#[test]
fn dropped_dialog_future_cancels_queued_work() {
    let (future, mut worker) = UnixStream::pair().unwrap();
    assert!(waiting_for_cancel(&mut worker).unwrap());
    drop(future);
    assert!(!waiting_for_cancel(&mut worker).unwrap());
}
fn cancelled() -> EffectResult {
    EffectResult::DialogMessage("cancel".into())
}
