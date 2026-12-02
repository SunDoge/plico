use super::gtk_thread;
use gtk::{Clipboard, TargetEntry, TargetFlags, gdk, glib::Cast};
use plico_renderer::{
    WakeCallback,
    transfer::{Data, FILE_LIST, TEXT, URI_LIST},
};
use std::sync::{Arc, Mutex, mpsc};

struct Offer {
    data: Arc<Mutex<Option<Data>>>,
    id: u64,
    released: mpsc::Sender<u64>,
    wake: WakeCallback,
}

impl Drop for Offer {
    fn drop(&mut self) {
        self.data.lock().unwrap().take();
        let _ = self.released.send(self.id);
        (self.wake)();
    }
}

impl Offer {
    fn provide(&self, selection: &gtk::SelectionData, format: &str) {
        let data = self.data.lock().unwrap().clone();
        if let Some(data) = data
            && let Ok(bytes) = data.read(format)
            && i32::try_from(bytes.len()).is_ok()
        {
            selection.set(&selection.target(), 8, &bytes);
        }
    }
}

pub(super) fn write(
    data: Arc<Mutex<Option<Data>>>,
    id: u64,
    released: mpsc::Sender<u64>,
    wake: WakeCallback,
) -> Result<(), String> {
    gtk_thread::call(move || {
        let targets = native_targets(&data.lock().unwrap().as_ref().unwrap().formats());
        let offer = Offer {
            data,
            id,
            released,
            wake,
        };
        let entries: Vec<_> = targets
            .iter()
            .enumerate()
            .map(|(index, (target, _))| {
                TargetEntry::new(target, TargetFlags::empty(), index as u32)
            })
            .collect();
        let clipboard = Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        clipboard.set_with_data(&entries, move |_, selection, info| {
            if let Some((_, format)) = targets.get(info as usize) {
                offer.provide(selection, format);
            }
        })
    })?
    .then_some(())
    .ok_or_else(|| "GTK could not acquire the clipboard selection".to_owned())
}

pub(super) fn relinquish(current: Arc<Mutex<Option<Data>>>) {
    let result = gtk_thread::call(move || {
        if current.lock().unwrap().take().is_some()
            && let Some(window) = gdk::selection_owner_get(&gdk::SELECTION_CLIPBOARD)
                .filter(|w| w.window_type() != gdk::WindowType::Foreign)
                .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
            && let Ok(window) = u32::try_from(window.xid())
        {
            super::super::clipboard::clear_window(window).map_err(|error| error.to_string())?;
        }
        Ok::<_, String>(())
    })
    .and_then(|result| result);
    if let Err(error) = result {
        tracing::warn!(%error, "could not relinquish X11 clipboard");
    }
}

fn native_targets(formats: &[&str]) -> Vec<(String, String)> {
    let mut targets = Vec::new();
    let mut add = |name: &str, format: &str| {
        if !targets.iter().any(|(target, _)| target == name) {
            targets.push((name.to_owned(), format.to_owned()));
        }
    };
    for &f in formats {
        if f == FILE_LIST {
            add(
                URI_LIST,
                if formats.contains(&URI_LIST) {
                    URI_LIST
                } else {
                    FILE_LIST
                },
            );
        } else {
            add(f, f);
        }
        if f == TEXT {
            add("UTF8_STRING", TEXT);
            add("text/plain;charset=utf-8", TEXT);
        }
    }
    targets
}
