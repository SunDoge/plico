//! Attach Wayland dialogs to exported toplevels, independently of the
//! file / message dialog service. WebKit brings its own GTK 3 dialogs.
use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};

type Object = *mut c_void;

pub(super) struct GtkParent {
    realize: unsafe extern "C" fn(Object),
    get_window: unsafe extern "C" fn(Object) -> Object,
    wayland_window_type: unsafe extern "C" fn() -> c_ulong,
    is_a: unsafe extern "C" fn(Object, c_ulong) -> c_int,
    set_parent: unsafe extern "C" fn(Object, *const c_char) -> c_int,
    // Keep the library and its dependencies alive for every stored symbol.
    _library: libloading::Library,
}

impl GtkParent {
    pub(super) fn load(soname: &str, is_gtk4: bool) -> Result<Self, libloading::Error> {
        // SAFETY: names and signatures are the GTK, GDK and GLib C APIs
        // for the GTK major version selected by the caller.
        unsafe {
            let library = libloading::Library::new(soname)?;
            Ok(Self {
                realize: *library.get(b"gtk_widget_realize\0")?,
                get_window: *library.get(
                    if is_gtk4 {
                        c"gtk_native_get_surface"
                    } else {
                        c"gtk_widget_get_window"
                    }
                    .to_bytes_with_nul(),
                )?,
                wayland_window_type: *library.get(
                    if is_gtk4 {
                        c"gdk_wayland_toplevel_get_type"
                    } else {
                        c"gdk_wayland_window_get_type"
                    }
                    .to_bytes_with_nul(),
                )?,
                is_a: *library.get(b"g_type_check_instance_is_a\0")?,
                set_parent: *library.get(
                    if is_gtk4 {
                        c"gdk_wayland_toplevel_set_transient_for_exported"
                    } else {
                        c"gdk_wayland_window_set_transient_for_exported"
                    }
                    .to_bytes_with_nul(),
                )?,
                _library: library,
            })
        }
    }

    #[cfg(feature = "dialogs")]
    pub(super) fn library(&self) -> &libloading::Library {
        &self._library
    }

    // The caller owns this GTK widget on the current thread.
    pub(super) unsafe fn bind_parent(&self, widget: Object, handle: &CStr) -> bool {
        // SAFETY: The widget and loaded toolkit are live during this call.
        unsafe {
            (self.realize)(widget);
            let window = (self.get_window)(widget);
            !window.is_null()
                && (self.is_a)(window, (self.wayland_window_type)()) != 0
                && (self.set_parent)(window, handle.as_ptr()) != 0
        }
    }
}

#[cfg(all(feature = "linux-webview", not(feature = "dialogs")))]
fn parent_api() -> Result<&'static GtkParent, String> {
    use std::sync::OnceLock;

    static PARENT: OnceLock<Result<GtkParent, String>> = OnceLock::new();
    PARENT
        .get_or_init(|| GtkParent::load("libgtk-3.so.0", false).map_err(|error| error.to_string()))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(all(feature = "linux-webview", feature = "dialogs"))]
use super::wayland_message::parent_api;

#[cfg(feature = "linux-webview")]
pub(super) fn bind_gtk_window(
    dialog: &impl gtk::prelude::IsA<gtk::Window>,
    parent: Option<&plico_window::DialogParent>,
) {
    let Some(handle) = parent.and_then(plico_window::DialogParent::current_handle) else {
        return;
    };
    let result = std::ffi::CString::new(handle)
        .map_err(|error| error.to_string())
        .and_then(|handle| {
            let gtk = parent_api()?;
            // SAFETY: The GTK owner invokes this while configuring a live dialog.
            unsafe { gtk.bind_parent(dialog.as_ptr().cast(), &handle) }
                .then_some(())
                .ok_or_else(|| "compositor parent could not be imported".into())
        });
    if let Err(error) = result {
        tracing::warn!(%error, "could not parent the Wayland WebView dialog");
    }
}
