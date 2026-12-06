//! Desktop playback. Pipeline control and frame conversion stay off the UI thread.
mod frame;
mod input;
#[cfg(feature = "gstreamer-wgpu")]
mod native_frames;
#[cfg(feature = "gstreamer-wgpu")]
mod surface;
mod worker;
#[cfg(feature = "gstreamer-wgpu")]
pub use {native_frames::GstreamerNv12Frame, surface::GstreamerSurface};

use input::Input;
use plico::{Bitmap, Image, UiContext, widgets::bitmap};
use snafu::Snafu;
use std::{
    path::Path,
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread::JoinHandle,
    time::Duration,
};
use worker::Command;

#[derive(Debug, Snafu)]
pub enum GstreamerError {
    #[snafu(display("Invalid video URI: {message}"))]
    Uri { message: String },
    #[snafu(display("Could not start GStreamer worker: {source}"))]
    Worker { source: std::io::Error },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GstreamerState {
    #[default]
    Loading,
    Buffering,
    Paused,
    Playing,
    Ended,
    Failed,
}

/// A decoded frame in stream time. Cloning shares the pixels.
#[derive(Clone, Debug)]
pub struct GstreamerFrame {
    pub image: Bitmap,
    pub timestamp: Option<Duration>,
}

#[derive(Clone, Debug, Default)]
pub struct GstreamerSnapshot {
    pub state: GstreamerState,
    pub wants_playback: bool,
    pub position: Duration,
    pub duration: Option<Duration>,
    /// Whether the pipeline has reported support for time-based seeking.
    pub seekable: bool,
    pub frame: Option<GstreamerFrame>,
    #[cfg(feature = "gstreamer-wgpu")]
    pub nv12_frame: Option<GstreamerNv12Frame>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct GstreamerOptions {
    pub autoplay: bool,
    pub looping: bool,
    /// Use a synchronized silent sink when false. Audio still decodes and follows pipeline timing.
    pub audio_output: bool,
    pub muted: bool,
    /// Publish compatible opaque video as NV12 for `GstreamerSurface`.
    #[cfg(feature = "gstreamer-wgpu")]
    pub prefer_nv12: bool,
}

impl Default for GstreamerOptions {
    fn default() -> Self {
        Self {
            autoplay: true,
            looping: false,
            audio_output: true,
            muted: false,
            #[cfg(feature = "gstreamer-wgpu")]
            prefer_nv12: false,
        }
    }
}

/// Owns a GStreamer pipeline and a mailbox holding its latest decoded picture.
pub struct GstreamerPlayer {
    commands: mpsc::Sender<Command>,
    snapshot: Arc<Mutex<GstreamerSnapshot>>,
    worker: Option<JoinHandle<()>>,
    #[cfg(feature = "gstreamer-wgpu")]
    surface_wake: Arc<Mutex<Option<plico_renderer::WakeCallback>>>,
}

impl GstreamerPlayer {
    pub fn open_path(
        path: impl AsRef<Path>,
        options: GstreamerOptions,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, GstreamerError> {
        Self::spawn(Input::Uri(file_uri(path.as_ref())?), options, wake)
    }

    pub fn open_url(
        url: &str,
        options: GstreamerOptions,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, GstreamerError> {
        let uri = url::Url::parse(url).map_err(|error| GstreamerError::Uri {
            message: error.to_string(),
        })?;
        Self::spawn(Input::Uri(uri.into()), options, wake)
    }

    /// Copy borrowed encoded media into a seekable in-memory source.
    pub fn open_bytes(
        bytes: &[u8],
        options: GstreamerOptions,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, GstreamerError> {
        Self::open_owned_bytes(bytes.to_vec(), options, wake)
    }

    /// Use owned bytes or a static slice as a seekable source without staging a copy.
    pub fn open_owned_bytes(
        bytes: impl AsRef<[u8]> + Send + 'static,
        options: GstreamerOptions,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, GstreamerError> {
        Self::spawn(
            Input::Bytes(Box::new(move || gstreamer::Buffer::from_slice(bytes))),
            options,
            wake,
        )
    }

    fn spawn(
        input: Input,
        options: GstreamerOptions,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, GstreamerError> {
        let snapshot = Arc::new(Mutex::new(GstreamerSnapshot {
            wants_playback: options.autoplay,
            ..Default::default()
        }));
        let (commands, receiver) = mpsc::channel();
        let updates = Arc::clone(&snapshot);
        let signal = commands.clone();
        #[cfg(feature = "gstreamer-wgpu")]
        let surface_wake: Arc<Mutex<Option<plico_renderer::WakeCallback>>> = Arc::default();
        #[cfg(feature = "gstreamer-wgpu")]
        let wake = {
            let surface_wake = surface_wake.clone();
            move || {
                wake();
                let surface = surface_wake.lock().unwrap().clone();
                if let Some(surface) = surface {
                    surface();
                }
            }
        };
        let worker = std::thread::Builder::new()
            .name("plico-gstreamer".into())
            .spawn(move || {
                worker::run(input, options, signal, receiver, &updates, &wake);
            })
            .map_err(|source| GstreamerError::Worker { source })?;
        Ok(Self {
            commands,
            snapshot,
            worker: Some(worker),
            #[cfg(feature = "gstreamer-wgpu")]
            surface_wake,
        })
    }

    /// Create the native wgpu surface for this player. Host it once via
    /// `SurfaceSource` and bind the matching static layout slot.
    #[cfg(feature = "gstreamer-wgpu")]
    pub fn surface(&self) -> GstreamerSurface {
        GstreamerSurface::new(self.snapshot.clone(), self.surface_wake.clone())
    }

    pub fn snapshot(&self) -> GstreamerSnapshot {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn play(&self) {
        let _ = self.commands.send(Command::Play(true));
    }

    pub fn pause(&self) {
        let _ = self.commands.send(Command::Play(false));
    }

    pub fn seek(&self, position: Duration) {
        let _ = self.commands.send(Command::Seek(position));
    }

    pub fn set_loop(&self, looping: bool) {
        let _ = self.commands.send(Command::Loop(looping));
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = self.commands.send(Command::Mute(muted));
    }

    /// Shut down and wait for the native pipeline to release its resources.
    pub fn close(mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for GstreamerPlayer {
    fn drop(&mut self) {
        if self.worker.is_some() {
            // A network source can spend time closing. Keep this off the UI thread.
            let _ = self.commands.send(Command::Shutdown);
        }
    }
}

fn file_uri(path: &Path) -> Result<String, GstreamerError> {
    let path = std::path::absolute(path).map_err(|error| GstreamerError::Uri {
        message: error.to_string(),
    })?;
    gstreamer::glib::filename_to_uri(path, None)
        .map(Into::into)
        .map_err(|error| GstreamerError::Uri {
            message: error.to_string(),
        })
}

/// Draw the latest decoded frame. Pass a component rebuild handle to the player
/// when opening it so new frames wake the window.
#[track_caller]
pub fn gstreamer_video<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    player: &GstreamerPlayer,
) -> Image<'u, 'e> {
    static POSTER: OnceLock<Bitmap> = OnceLock::new();
    let snapshot = player.snapshot.lock().unwrap();
    let image = snapshot
        .frame
        .as_ref()
        .map(|frame| &frame.image)
        .unwrap_or_else(|| {
            POSTER
                .get_or_init(|| Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("valid poster"))
        });
    bitmap(cx, image)
}
