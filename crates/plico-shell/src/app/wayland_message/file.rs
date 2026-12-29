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
    #[cfg(not(gtk3_owner))]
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
        let library = gtk.parent.library();
        // SAFETY: GTK and GLib APIs. The GTK owner retains the library.
        unsafe {
            let (set_folder, files) = match &gtk.event_loop {
                DialogLoop::Gtk3 { .. } => (
                    *library.get(b"gtk_file_chooser_set_current_folder_file\0")?,
                    Files::Gtk3 {
                        get: *library.get(b"gtk_file_chooser_get_files\0")?,
                        free_list: *library.get(b"g_slist_free\0")?,
                        confirm_overwrite: *library
                            .get(b"gtk_file_chooser_set_do_overwrite_confirmation\0")?,
                    },
                ),
                #[cfg(not(gtk3_owner))]
                DialogLoop::Gtk4(_) => (
                    *library.get(b"gtk_file_chooser_set_current_folder\0")?,
                    Files::Gtk4 {
                        get: *library.get(b"gtk_file_chooser_get_files\0")?,
                        len: *library.get(b"g_list_model_get_n_items\0")?,
                        item: *library.get(b"g_list_model_get_item\0")?,
                    },
                ),
            };
            Ok(Self {
                new: *library.get(b"gtk_file_chooser_dialog_new\0")?,
                set_modal: *library.get(b"gtk_window_set_modal\0")?,
                set_multiple: *library.get(b"gtk_file_chooser_set_select_multiple\0")?,
                set_folder,
                set_name: *library.get(b"gtk_file_chooser_set_current_name\0")?,
                new_file: *library.get(b"g_file_new_for_path\0")?,
                path: *library.get(b"g_file_get_path\0")?,
                free: *library.get(b"g_free\0")?,
                unref: *library.get(b"g_object_unref\0")?,
                new_filter: *library.get(b"gtk_file_filter_new\0")?,
                set_filter_name: *library.get(b"gtk_file_filter_set_name\0")?,
                add_pattern: *library.get(b"gtk_file_filter_add_pattern\0")?,
                add_filter: *library.get(b"gtk_file_chooser_add_filter\0")?,
                is_floating: *library.get(b"g_object_is_floating\0")?,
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
                #[cfg(not(gtk3_owner))]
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
                #[cfg(not(gtk3_owner))]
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
