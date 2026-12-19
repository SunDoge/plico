//! A parented GTK file chooser for sessions without the FileChooser portal.
use super::*;
use crate::system::{FileDialog, FileMode};
use std::ptr::null_mut;

#[repr(C)]
struct SList {
    data: Object,
    next: *mut SList,
}

enum Files {
    Gtk3 {
        get: unsafe extern "C" fn(Object) -> *mut SList,
        free_list: unsafe extern "C" fn(*mut SList),
        confirm_overwrite: unsafe extern "C" fn(Object, c_int),
    },
    #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
    Gtk4 {
        get: unsafe extern "C" fn(Object) -> Object,
        len: unsafe extern "C" fn(Object) -> c_uint,
        item: unsafe extern "C" fn(Object, c_uint) -> Object,
    },
}

struct Chooser {
    new: unsafe extern "C" fn(*const c_char, Object, c_int, *const c_char, ...) -> Object,
    set_modal: unsafe extern "C" fn(Object, c_int),
    set_multiple: unsafe extern "C" fn(Object, c_int),
    set_folder: unsafe extern "C" fn(Object, Object, *mut Object) -> c_int,
    set_name: unsafe extern "C" fn(Object, *const c_char),
    new_file: unsafe extern "C" fn(*const c_char) -> Object,
    path: unsafe extern "C" fn(Object) -> *mut c_char,
    free: unsafe extern "C" fn(Object),
    unref: unsafe extern "C" fn(Object),
    new_filter: unsafe extern "C" fn() -> Object,
    set_filter_name: unsafe extern "C" fn(Object, *const c_char),
    add_pattern: unsafe extern "C" fn(Object, *const c_char),
    add_filter: unsafe extern "C" fn(Object, Object),
    is_floating: unsafe extern "C" fn(Object) -> c_int,
    files: Files,
}

impl Chooser {
    fn load(gtk: &Gtk) -> Result<Self, libloading::Error> {
        let library = &gtk.library;
        macro_rules! sym {
            ($name:literal) => {
                *library.get(concat!($name, "\0").as_bytes())?
            };
        }
        // SAFETY: GTK and GLib APIs. The GTK owner retains the library.
        unsafe {
            let (set_folder, files) = match &gtk.event_loop {
                DialogLoop::Gtk3 { .. } => (
                    sym!("gtk_file_chooser_set_current_folder_file"),
                    Files::Gtk3 {
                        get: sym!("gtk_file_chooser_get_files"),
                        free_list: sym!("g_slist_free"),
                        confirm_overwrite: sym!("gtk_file_chooser_set_do_overwrite_confirmation"),
                    },
                ),
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                DialogLoop::Gtk4(_) => (
                    sym!("gtk_file_chooser_set_current_folder"),
                    Files::Gtk4 {
                        get: sym!("gtk_file_chooser_get_files"),
                        len: sym!("g_list_model_get_n_items"),
                        item: sym!("g_list_model_get_item"),
                    },
                ),
            };
            Ok(Self {
                new: sym!("gtk_file_chooser_dialog_new"),
                set_modal: sym!("gtk_window_set_modal"),
                set_multiple: sym!("gtk_file_chooser_set_select_multiple"),
                set_folder,
                set_name: sym!("gtk_file_chooser_set_current_name"),
                new_file: sym!("g_file_new_for_path"),
                path: sym!("g_file_get_path"),
                free: sym!("g_free"),
                unref: sym!("g_object_unref"),
                new_filter: sym!("gtk_file_filter_new"),
                set_filter_name: sym!("gtk_file_filter_set_name"),
                add_pattern: sym!("gtk_file_filter_add_pattern"),
                add_filter: sym!("gtk_file_chooser_add_filter"),
                is_floating: sym!("g_object_is_floating"),
                files,
            })
        }
    }

    unsafe fn paths(&self, dialog: Object) -> Vec<String> {
        let mut paths = Vec::new();
        let mut add = |file: Object| {
            // SAFETY: each returned GFile is owned by the caller.
            unsafe {
                let name = (self.path)(file);
                if !name.is_null() {
                    paths.push(CStr::from_ptr(name).to_string_lossy().into_owned());
                    (self.free)(name.cast());
                }
                (self.unref)(file);
            }
        };
        unsafe {
            match self.files {
                Files::Gtk3 { get, free_list, .. } => {
                    let head = get(dialog);
                    let mut current = head;
                    while let Some(item) = current.as_ref() {
                        add(item.data);
                        current = item.next;
                    }
                    free_list(head);
                }
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                Files::Gtk4 { get, len, item } => {
                    let model = get(dialog);
                    if !model.is_null() {
                        for index in 0..len(model) {
                            let file = item(model, index);
                            if !file.is_null() {
                                add(file);
                            }
                        }
                        (self.unref)(model);
                    }
                }
            }
        }
        paths
    }
}

pub(super) fn present_file(
    gtk: &Gtk,
    handle: Option<String>,
    request: FileDialog,
    cancel: UnixStream,
) -> Result<EffectResult, libloading::Error> {
    let handle = handle.map(|handle| c_string(&handle));
    let chooser = Chooser::load(gtk)?;
    let (action, label) = match request.mode {
        FileMode::Open { .. } => (0, c"_Open"),
        FileMode::Save => (1, c"_Save"),
        FileMode::Directory => (2, c"_Select"),
    };
    let title = c_string(
        request
            .title
            .as_deref()
            .unwrap_or_else(|| request.mode.default_title()),
    );

    // SAFETY: the chooser, filter objects and returned model belong to this
    // GTK thread. All C string arguments are terminated.
    unsafe {
        let dialog = (chooser.new)(title.as_ptr(), null_mut(), action, std::ptr::null());
        if dialog.is_null() {
            return Ok(failed("GTK could not create a file chooser"));
        }
        (chooser.set_modal)(dialog, 1);
        (gtk.add_button)(dialog, c"_Cancel".as_ptr(), CANCEL);
        (gtk.add_button)(dialog, label.as_ptr(), ACCEPT);
        (gtk.set_default_response)(dialog, ACCEPT);
        if matches!(request.mode, FileMode::Open { multiple: true }) {
            (chooser.set_multiple)(dialog, 1);
        }
        if let Some(directory) = request.directory.as_deref() {
            let file = (chooser.new_file)(c_string(directory).as_ptr());
            (chooser.set_folder)(dialog, file, null_mut());
            (chooser.unref)(file);
        }
        if request.mode == FileMode::Save {
            match chooser.files {
                Files::Gtk3 {
                    confirm_overwrite, ..
                } => confirm_overwrite(dialog, 1),
                #[cfg(not(any(feature = "linux-webview", feature = "x11-clipboard")))]
                Files::Gtk4 { .. } => {}
            }
            if let Some(name) = request.default_name.as_deref() {
                (chooser.set_name)(dialog, c_string(name).as_ptr());
            }
        }
        for filter in &request.filters {
            let object = (chooser.new_filter)();
            (chooser.set_filter_name)(object, c_string(&filter.name).as_ptr());
            for extension in &filter.extensions {
                if extension.is_empty() || extension == "*" {
                    (chooser.add_pattern)(object, c"*".as_ptr());
                } else {
                    (chooser.add_pattern)(object, c_string(&format!("*.{extension}")).as_ptr());
                }
            }
            let floating = (chooser.is_floating)(object) != 0;
            (chooser.add_filter)(dialog, object);
            if !floating {
                (chooser.unref)(object);
            }
        }
        Ok(
            gtk.run_dialog(dialog, handle.as_deref(), &cancel, |response| {
                if response != ACCEPT {
                    return EffectResult::DialogPaths(None);
                }
                let paths = chooser.paths(dialog);
                if paths.is_empty() {
                    failed("GTK selected no locally accessible paths")
                } else {
                    EffectResult::DialogPaths(Some(paths))
                }
            }),
        )
    }
}
