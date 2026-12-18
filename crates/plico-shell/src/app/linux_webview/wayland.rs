//! GTK owns its own Wayland connection. It cannot adopt a wl_surface from
//! Plico's connection, so let WebKit paint to GTK's offscreen backing store.
mod dialog;
mod ime;
mod input;
use super::*;
pub(super) use input::{Input, Routing};
use plico_renderer::{FrameSource, UiEvent};
use std::sync::Mutex;
use webkit2gtk::SettingsExt;

#[derive(Default, Clone)]
pub(super) struct Frames {
    images: Arc<Mutex<HashMap<EmbeddedViewKey, peniko::ImageData>>>,
    ime: ime::Snapshots,
    dialog_parent: Arc<Mutex<Option<plico_window::DialogParent>>>,
}
impl Frames {
    pub(super) fn new(dialog_parent: Option<plico_window::DialogParent>) -> Self {
        Self {
            dialog_parent: Arc::new(Mutex::new(dialog_parent)),
            ..Self::default()
        }
    }

    pub(super) fn set_dialog_parent(&self, parent: Option<plico_window::DialogParent>) {
        *self.dialog_parent.lock().unwrap() = parent;
    }

    fn dialog_parent(&self) -> Option<plico_window::DialogParent> {
        self.dialog_parent.lock().unwrap().clone()
    }

    pub(super) fn ime_snapshot(&self, key: EmbeddedViewKey) -> Option<plico_renderer::ImeState> {
        self.ime.get(key)
    }
    pub(super) fn publish(&self, source: &mut dyn FrameSource) -> bool {
        let pending = std::mem::take(&mut *self.images.lock().unwrap());
        let changed = !pending.is_empty();
        for (key, image) in pending {
            source.set_embedded_view_image(key, image);
        }
        changed
    }
    fn snapshot(&self, key: EmbeddedViewKey, window: &gtk::OffscreenWindow) {
        let Some(p) = window.pixbuf() else {
            return;
        };
        let (width, height) = (p.width() as u32, p.height() as u32);
        let rgba = if p.has_alpha() {
            p
        } else {
            let Ok(p) = p.add_alpha(false, 0, 0, 0) else {
                return;
            };
            p
        };
        let bytes = rgba.read_pixel_bytes();
        let stride = rgba.rowstride() as usize;
        let row = width as usize * 4;
        // Keep GTK's immutable storage when rows are tightly packed.
        let data = if stride == row {
            peniko::Blob::new(Arc::new(bytes))
        } else {
            let mut packed = Vec::with_capacity(row * height as usize);
            for line in bytes.chunks(stride).take(height as usize) {
                packed.extend_from_slice(&line[..row]);
            }
            peniko::Blob::new(Arc::new(packed))
        };
        let image = peniko::ImageData {
            data,
            format: peniko::ImageFormat::Rgba8,
            alpha_type: peniko::ImageAlphaType::Alpha,
            width,
            height,
        };
        self.images.lock().unwrap().insert(key, image);
    }
}

struct Page {
    parent: u32,
    window: gtk::OffscreenWindow,
    browser: webkit2gtk::WebView,
    dialogs: dialog::Dialogs,
    contacts: input::Contacts,
    ime: ime::Ime,
    display_zoom: f64,
    page_zoom: f64,
    pinch_start: Option<f64>,
}
impl Page {
    fn new(parent: u32, context: &webkit2gtk::WebContext, exit: TabExit) -> Self {
        let window = gtk::OffscreenWindow::new();
        let browser = webkit2gtk::WebView::with_context(context);
        if let Some(settings) = WebViewExt::settings(&browser) {
            // A DMABUF layer bypasses the offscreen window's Cairo surface.
            settings
                .set_hardware_acceleration_policy(webkit2gtk::HardwareAccelerationPolicy::Never);
        }
        window.add(&browser);
        let dialogs = dialog::Dialogs::default();
        let key = exit.key;
        let frames = exit.frames.expect("Wayland frame sink");
        dialogs.attach(&browser, &window, frames.clone());
        let wake = exit.wake.clone();
        let ime = ime::Ime::attach(&browser, key, frames.ime.clone(), wake.clone());
        window.connect_damage_event(move |w, _| {
            if w.is_visible() {
                frames.snapshot(key, w);
                wake();
            }
            false
        });
        browser.connect_local("focus", false, move |args| {
            let direction = args[1].get::<gtk::DirectionType>().unwrap();
            let backwards = match direction {
                gtk::DirectionType::TabForward => false,
                gtk::DirectionType::TabBackward => true,
                _ => return Some(false.to_value()),
            };
            let target = args[0].get::<webkit2gtk::WebView>().unwrap();
            if target.focus_child().is_some() {
                return Some(false.to_value());
            }
            if exit
                .sender
                .send(EmbeddedViewFocus { key, backwards })
                .is_ok()
            {
                (exit.wake)();
            }
            Some(true.to_value())
        });
        Self {
            parent,
            window,
            browser,
            dialogs,
            contacts: Default::default(),
            ime,
            display_zoom: 1.,
            page_zoom: 1.,
            pinch_start: None,
        }
    }
    fn pinch(&mut self, phase: plico_renderer::GesturePhase, delta: f64) {
        use plico_renderer::GesturePhase::*;
        match phase {
            Started => self.pinch_start = Some(self.page_zoom),
            Changed if self.pinch_start.is_some() && delta.is_finite() && delta > -1. => {
                self.page_zoom = (self.page_zoom * (1. + delta)).clamp(0.5, 3.);
                self.apply_zoom();
            }
            Ended => self.pinch_start = None,
            Cancelled => {
                if let Some(start) = self.pinch_start.take() {
                    self.page_zoom = start;
                    self.apply_zoom();
                }
            }
            _ => {}
        }
    }
    fn apply_zoom(&self) {
        self.browser
            .set_zoom_level(self.display_zoom * self.page_zoom);
    }
    fn place(&mut self, p: &EmbeddedViewPlacement, scale: f64) {
        let backing = f64::from(self.window.scale_factor().max(1));
        let size = |n: f64| (n * scale / backing).round().clamp(1., 16384.) as i32;
        let width = size(p.frame[2] - p.frame[0]);
        let height = size(p.frame[3] - p.frame[1]);
        let dpi = gtk::prelude::WidgetExt::screen(&self.window).map_or(96., |s| s.resolution());
        self.display_zoom = page_zoom(f64::from(width) * backing, p.layout_size[0], backing, dpi);
        self.apply_zoom();
        self.window.set_size_request(width, height);
        self.window.resize(width, height);
        self.window.show_all();
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        self.contacts.cancel(&self.browser);
        self.ime.blur();
        self.dialogs.cancel();
        // SAFETY: this is the GTK owner thread and the view has been retired.
        unsafe { self.window.destroy() };
    }
}

#[derive(Default)]
pub(super) struct Host {
    pages: HashMap<EmbeddedViewKey, Page>,
    context: Option<webkit2gtk::WebContext>,
}
impl Host {
    pub(super) fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Create(parent, exit, reply) => {
                let context = self.context.get_or_insert_with(webkit2gtk::WebContext::new);
                self.pages
                    .insert(exit.key, Page::new(parent, context, exit));
                let _ = reply.send(Ok(()));
            }
            Command::Place {
                parent,
                placements,
                scale,
                live,
                ..
            } => {
                self.pages.retain(|k, page| {
                    if page.parent != parent {
                        return true;
                    }
                    if let Some(p) = placements.iter().find(|p| p.key == *k) {
                        if !p.interactive {
                            page.contacts.cancel(&page.browser);
                            page.ime.blur();
                            page.pinch(plico_renderer::GesturePhase::Cancelled, 0.);
                        }
                        page.place(p, scale);
                        true
                    } else {
                        page.contacts.cancel(&page.browser);
                        page.ime.blur();
                        page.pinch(plico_renderer::GesturePhase::Cancelled, 0.);
                        page.window.hide();
                        page.dialogs.cancel();
                        live.contains(k)
                    }
                });
            }
            Command::Navigate(key, navigation) => {
                if let Some(page) = self.pages.get(&key) {
                    match navigation {
                        Navigation::Uri(uri) => page.browser.load_uri(&uri),
                        Navigation::Html(html, base) => {
                            page.browser.load_html(&html, base.as_deref())
                        }
                    }
                }
            }
            Command::Input(key, event) => {
                if let Some(p) = self.pages.get_mut(&key) {
                    match event {
                        Input::Ime(event, client) => p.ime.input(event, client),
                        Input::Pinch(phase, delta) => p.pinch(phase, delta),
                        Input::Blur => {
                            event.send(&p.browser, &mut p.contacts);
                            p.ime.blur();
                        }
                        _ => event.send(&p.browser, &mut p.contacts),
                    }
                }
            }
            Command::Focus(f) => {
                if let Some(p) = self.pages.get_mut(&f.key) {
                    p.browser.grab_focus();
                    Input::Focus.send(&p.browser, &mut p.contacts);
                    keyboard::send_tab(&p.browser, f.backwards);
                }
            }
            Command::Close(k) => {
                if self.pages.get(&k).is_some_and(|p| !p.window.is_visible()) {
                    self.pages.remove(&k);
                }
            }
            Command::Destroy(parent, reply) => {
                self.pages.retain(|_, p| p.parent != parent);
                if self.pages.is_empty() {
                    self.context = None;
                }
                let _ = reply.send(());
            }
        }
    }
}
