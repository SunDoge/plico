//! Browser-owned system video playback. The HTML media element retains its
//! audio track and playback clock; a fresh picture can be painted as a Bitmap.
mod view;
use js_sys::Function;
use plico::{Bitmap, BitmapError};
use snafu::Snafu;
use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub use view::browser_video;
use wasm_bindgen::{JsCast, prelude::*};

#[wasm_bindgen(module = "/src/browser/element.js")]
extern "C" {
    #[derive(Clone)]
    type VideoElement;
    #[wasm_bindgen(static_method_of = VideoElement, js_name = fromBytes, catch)]
    fn from_bytes(bytes: &[u8], mime: &str, wake: &Function) -> Result<VideoElement, JsValue>;
    #[wasm_bindgen(static_method_of = VideoElement, js_name = fromUrl, catch)]
    fn from_url(url: &str, wake: &Function) -> Result<VideoElement, JsValue>;
    #[wasm_bindgen(method)]
    fn play(this: &VideoElement);
    #[wasm_bindgen(method)]
    fn pause(this: &VideoElement);
    #[wasm_bindgen(method, catch)]
    fn seek(this: &VideoElement, seconds: f64) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn rate(this: &VideoElement, speed: f64) -> Result<(), JsValue>;
    #[wasm_bindgen(method)]
    fn muted(this: &VideoElement, value: bool);
    #[wasm_bindgen(method, js_name = loop)]
    fn set_loop(this: &VideoElement, value: bool);
    #[wasm_bindgen(method)]
    fn volume(this: &VideoElement, value: f64);
    #[wasm_bindgen(method)]
    fn presentation(this: &VideoElement, visible: bool, reduced: bool);
    #[wasm_bindgen(method, catch)]
    fn frame(this: &VideoElement) -> Result<Option<web_sys::ImageData>, JsValue>;
    #[wasm_bindgen(method)]
    fn state(this: &VideoElement) -> String;
    #[wasm_bindgen(method)]
    fn error(this: &VideoElement) -> Option<String>;
    #[wasm_bindgen(method)]
    fn position(this: &VideoElement) -> f64;
    #[wasm_bindgen(method)]
    fn duration(this: &VideoElement) -> f64;
    #[wasm_bindgen(method, js_name = isMuted)]
    fn is_muted(this: &VideoElement) -> bool;
    #[wasm_bindgen(method, js_name = isPlaying)]
    fn is_playing(this: &VideoElement) -> bool;
    #[wasm_bindgen(method, js_name = wantsPlayback)]
    fn wants_playback(this: &VideoElement) -> bool;
    #[wasm_bindgen(method, js_name = currentRate)]
    fn current_rate(this: &VideoElement) -> f64;
    #[wasm_bindgen(method, js_name = currentVolume)]
    fn current_volume(this: &VideoElement) -> f64;
    #[wasm_bindgen(method)]
    fn close(this: &VideoElement);
}

#[derive(Debug, Snafu)]
pub enum BrowserVideoError {
    #[snafu(display("browser media operation failed: {message}"))]
    Browser { message: String },
    #[snafu(display("invalid decoded video frame: {source}"))]
    Frame { source: BitmapError },
}

fn browser_error(value: JsValue) -> BrowserVideoError {
    let message = value
        .dyn_ref::<js_sys::Error>()
        .and_then(|error| error.message().as_string())
        .or_else(|| value.as_string())
        .unwrap_or_else(|| format!("{value:?}"));
    BrowserVideoError::Browser { message }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserVideoState {
    Loading,
    Ready,
    Buffering,
    Ended,
    Failed,
    Closed,
}

/// Browser-decoded video and audio. Store the player in application or component
/// state and mount a picture with [`browser_video`]. Drop closes the element.
pub struct BrowserVideoPlayer {
    element: VideoElement,
    _wake: Closure<dyn FnMut()>,
    binding: Rc<view::Binding>,
    picture: RefCell<Option<Bitmap>>,
    frame_error: RefCell<Option<String>>,
    autoplay: Cell<bool>,
}

impl BrowserVideoPlayer {
    /// Open a clip for a declarative view. Playback starts on first mount.
    pub fn open(bytes: &[u8], mime: &str) -> Result<Self, BrowserVideoError> {
        let player = Self::from_bytes(bytes, mime, || {})?;
        player.autoplay.set(true);
        Ok(player)
    }

    /// Open a streaming URL for a declarative view.
    pub fn open_url(url: &str) -> Result<Self, BrowserVideoError> {
        let player = Self::from_url(url, || {})?;
        player.autoplay.set(true);
        Ok(player)
    }

    /// Pass an empty MIME type to infer WebM, QuickTime or MP4 from the container header.
    pub fn from_bytes(
        bytes: &[u8],
        mime: &str,
        wake: impl FnMut() + 'static,
    ) -> Result<Self, BrowserVideoError> {
        Self::with_loader(wake, |notify| VideoElement::from_bytes(bytes, mime, notify))
    }

    /// Stream a URL using the browser media loader. To read pixels from
    /// another origin, its server must allow anonymous CORS requests.
    /// Ownership of a caller-supplied blob URL stays with the caller.
    pub fn from_url(url: &str, wake: impl FnMut() + 'static) -> Result<Self, BrowserVideoError> {
        Self::with_loader(wake, |notify| VideoElement::from_url(url, notify))
    }

    fn with_loader(
        mut wake: impl FnMut() + 'static,
        load: impl FnOnce(&Function) -> Result<VideoElement, JsValue>,
    ) -> Result<Self, BrowserVideoError> {
        let binding = Rc::new(view::Binding::default());
        let mounted = binding.clone();
        let wake = Closure::new(move || {
            mounted.notify();
            wake();
        });
        let element = load(wake.as_ref().unchecked_ref()).map_err(browser_error)?;
        Ok(Self {
            element,
            _wake: wake,
            binding,
            picture: Default::default(),
            frame_error: Default::default(),
            autoplay: Cell::new(false),
        })
    }
    pub fn play(&self) {
        self.autoplay.set(false);
        self.element.play();
    }
    pub fn pause(&self) {
        self.autoplay.set(false);
        self.element.pause();
    }
    pub fn playing(&self) -> bool {
        self.element.is_playing()
    }
    /// Playback intent persists while visibility or reduced motion holds the media.
    pub fn wants_playback(&self) -> bool {
        self.element.wants_playback()
    }
    pub fn state(&self) -> BrowserVideoState {
        if self.frame_error.borrow().is_some() {
            return BrowserVideoState::Failed;
        }
        match self.element.state().as_str() {
            "loading" => BrowserVideoState::Loading,
            "ready" => BrowserVideoState::Ready,
            "buffering" => BrowserVideoState::Buffering,
            "ended" => BrowserVideoState::Ended,
            "closed" => BrowserVideoState::Closed,
            _ => BrowserVideoState::Failed,
        }
    }
    pub fn error(&self) -> Option<String> {
        self.frame_error
            .borrow()
            .clone()
            .or_else(|| self.element.error())
    }
    pub fn seek(&self, at: Duration) -> Result<(), BrowserVideoError> {
        self.element.seek(at.as_secs_f64()).map_err(browser_error)
    }
    pub fn position(&self) -> Duration {
        Duration::try_from_secs_f64(self.element.position()).unwrap_or_default()
    }
    pub fn duration(&self) -> Option<Duration> {
        Duration::try_from_secs_f64(self.element.duration()).ok()
    }
    pub fn set_loop(&self, enabled: bool) {
        self.element.set_loop(enabled);
    }
    pub fn set_rate(&self, rate: f64) -> Result<(), BrowserVideoError> {
        self.element
            .rate(if rate > 0. && rate.is_finite() {
                rate
            } else {
                1.
            })
            .map_err(browser_error)
    }
    pub fn rate(&self) -> f64 {
        self.element.current_rate()
    }
    pub fn set_volume(&self, volume: f64) {
        if volume.is_finite() {
            self.element.volume(volume.clamp(0., 1.));
        }
    }
    pub fn volume(&self) -> f64 {
        self.element.current_volume()
    }
    pub fn set_muted(&self, muted: bool) {
        self.element.muted(muted);
    }
    pub fn muted(&self) -> bool {
        self.element.is_muted()
    }
    /// Muted media holds when unmounted, hidden or motion is reduced. Audible
    /// media keeps its clock running. Document visibility and the system
    /// reduced-motion preference are also observed directly by the backend.
    pub fn set_presentation(&self, visible: bool, reduced_motion: bool) {
        self.element.presentation(visible, reduced_motion);
    }
    /// Return a new picture only after the decoder presents one. Retain the
    /// last bitmap in the view while paused or waiting for the next frame.
    pub fn take_frame(&self) -> Result<Option<Bitmap>, BrowserVideoError> {
        let Some(frame) = self.element.frame().map_err(browser_error)? else {
            return Ok(None);
        };
        Bitmap::from_rgba(frame.width(), frame.height(), frame.data().0)
            .map(Some)
            .map_err(|source| BrowserVideoError::Frame { source })
    }
    pub fn close(&self) {
        self.element.close();
    }
}
impl Drop for BrowserVideoPlayer {
    fn drop(&mut self) {
        self.element.close();
    }
}
