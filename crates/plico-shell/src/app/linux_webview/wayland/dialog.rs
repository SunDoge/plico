//! Use a mapped GTK window so the compositor delivers input to the dialog.
use gtk::prelude::*;
use std::{cell::RefCell, rc::Rc};
use webkit2gtk::{FileChooserRequestExt, ScriptDialog, ScriptDialogType, WebViewExt};

use crate::app::wayland_message::bind_gtk_window;

use super::Frames;

#[derive(Default, Clone)]
pub(super) struct Dialogs(Rc<RefCell<Option<gtk::Dialog>>>);

impl Dialogs {
    pub(super) fn attach(
        &self,
        browser: &webkit2gtk::WebView,
        parent: &gtk::OffscreenWindow,
        frames: Frames,
    ) {
        self.attach_file_chooser(browser, parent, frames.clone());
        let pending = Rc::downgrade(&self.0);
        let parent = parent.downgrade();
        browser.connect_script_dialog(move |browser, request| {
            let Some(pending) = pending.upgrade() else {
                return false;
            };
            if !parent.upgrade().is_some_and(|parent| parent.is_visible())
                || pending.borrow().is_some()
            {
                // Returning true without retaining the request dismisses it.
                return true;
            }

            use ScriptDialogType::*;
            let kind = request.dialog_type();
            let (accept, cancel) = match kind {
                Alert => ("Close", None),
                Confirm | Prompt => ("OK", Some("Cancel")),
                BeforeUnloadConfirm => ("Leave", Some("Stay")),
                _ => return false,
            };
            let title = browser
                .uri()
                .and_then(|uri| url::Url::parse(uri.as_str()).ok())
                .filter(|uri| uri.host_str().is_some())
                .map(|uri| format!("JavaScript · {}", uri.origin().ascii_serialization()))
                .unwrap_or_else(|| "JavaScript dialog".to_owned());
            let dialog = gtk::Dialog::builder()
                .title(title)
                .modal(true)
                .default_width(360)
                .build();
            if let Some(cancel) = cancel {
                dialog.add_button(cancel, gtk::ResponseType::Cancel);
            }
            dialog.add_button(accept, gtk::ResponseType::Accept);
            dialog.set_default_response(gtk::ResponseType::Accept);
            let content = dialog.content_area();
            content.set_border_width(16);
            content.set_spacing(12);
            let message = request.message().unwrap_or_default();
            let label = gtk::Label::builder()
                .label(message.as_str())
                .wrap(true)
                .max_width_chars(48)
                .selectable(true)
                .build();
            content.add(&label);
            let entry = if kind == Prompt {
                let entry = gtk::Entry::builder().activates_default(true).build();
                entry.set_text(request.prompt_get_default_text().as_deref().unwrap_or(""));
                content.add(&entry);
                Some(entry)
            } else {
                None
            };
            let request: ScriptDialog = request.clone();
            let result = Rc::downgrade(&pending);
            let entry_focus = entry.clone();
            dialog.connect_response(move |dialog, response| {
                if let Some(pending) = result.upgrade() {
                    pending.borrow_mut().take();
                }
                let accepted = response == gtk::ResponseType::Accept;
                match kind {
                    Confirm | BeforeUnloadConfirm => request.confirm_set_confirmed(accepted),
                    Prompt if accepted => request.prompt_set_text(
                        entry
                            .as_ref()
                            .map(gtk::Entry::text)
                            .as_deref()
                            .unwrap_or(""),
                    ),
                    _ => {}
                }
                request.close();
                // SAFETY: GTK's owner thread has finished using this widget.
                unsafe { dialog.destroy() };
            });
            *pending.borrow_mut() = Some(dialog.clone());
            bind_gtk_window(&dialog, frames.dialog_parent().as_ref());
            dialog.show_all();
            if let Some(entry) = entry_focus {
                entry.grab_focus();
                entry.select_region(0, -1);
            }
            dialog.present();
            true
        });
    }

    fn attach_file_chooser(
        &self,
        browser: &webkit2gtk::WebView,
        parent: &gtk::OffscreenWindow,
        frames: Frames,
    ) {
        let pending = Rc::downgrade(&self.0);
        let parent = parent.downgrade();
        browser.connect_run_file_chooser(move |_, request| {
            let Some(pending) = pending.upgrade() else {
                return false;
            };
            if pending.borrow().is_some() || !parent.upgrade().is_some_and(|w| w.is_visible()) {
                request.cancel();
                return true;
            }
            let dialog = gtk::FileChooserDialog::with_buttons(
                Some("Select files"),
                gtk::Window::NONE,
                gtk::FileChooserAction::Open,
                &[
                    ("Cancel", gtk::ResponseType::Cancel),
                    ("Open", gtk::ResponseType::Accept),
                ],
            );
            dialog.set_modal(true);
            dialog.set_local_only(true);
            dialog.set_select_multiple(request.selects_multiple());
            dialog.set_default_response(gtk::ResponseType::Accept);
            if let Some(filter) = request.mime_types_filter() {
                dialog.add_filter(filter);
            }
            for file in request.selected_files() {
                dialog.select_filename(file.as_str());
            }
            let request = request.clone();
            let result = Rc::downgrade(&pending);
            dialog.connect_response(move |dialog, response| {
                if let Some(pending) = result.upgrade() {
                    pending.borrow_mut().take();
                }
                let files = if response == gtk::ResponseType::Accept {
                    dialog.filenames()
                } else {
                    Vec::new()
                };
                if files.is_empty() {
                    request.cancel();
                } else {
                    select_files(&request, &files);
                }
                // SAFETY: this is the GTK owner thread and the picker has completed.
                unsafe { dialog.destroy() };
            });
            *pending.borrow_mut() = Some(dialog.clone().upcast());
            bind_gtk_window(&dialog, frames.dialog_parent().as_ref());
            dialog.show();
            dialog.present();
            true
        });
    }

    pub(super) fn cancel(&self) {
        let dialog = self.0.borrow_mut().take();
        if let Some(dialog) = dialog {
            dialog.response(gtk::ResponseType::Cancel);
        }
    }
}

fn select_files(request: &webkit2gtk::FileChooserRequest, files: &[std::path::PathBuf]) {
    use gtk::glib::translate::{ToGlibContainerFromSlice, ToGlibPtr};
    let (paths, _storage) = ToGlibContainerFromSlice::to_glib_none_from_slice(files);
    // SAFETY: GLib marshals the selected native paths to a null-terminated array.
    // The request and array live for the duration of this synchronous call.
    unsafe {
        webkit2gtk::ffi::webkit_file_chooser_request_select_files(request.to_glib_none().0, paths)
    };
}
