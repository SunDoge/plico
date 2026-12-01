//! Host-decoded video frames. Adapted from MyGO ui/video.go at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc, see licenses/MyGo-MIT.txt.
mod player;
mod source;
#[cfg(not(target_arch = "wasm32"))]
mod worker;
const AHEAD: usize = 2;

pub use player::FramePlayer;
use snafu::Snafu;
use std::{
    error::Error,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

pub type DecodeResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Debug, Snafu)]
pub enum FramePlayerError {
    #[snafu(display("video has no frames"))]
    Empty,
    #[snafu(display("video decoder failed: {source}"))]
    Decode {
        source: Box<dyn Error + Send + Sync>,
    },
    #[snafu(display("could not start the video decoder: {source}"))]
    Worker { source: std::io::Error },
}

/// Owned pixels or another immutable frame payload. Zero duration means 100 ms.
#[derive(Clone, Debug)]
pub struct VideoFrame<T> {
    pub image: T,
    pub duration: Duration,
}

impl<T> VideoFrame<T> {
    fn normalized(self) -> Self {
        Self {
            duration: if self.duration.is_zero() {
                Duration::from_millis(100)
            } else {
                self.duration
            },
            ..self
        }
    }
}

/// Replaced on each seek and cancelled on close. Decoders with blocking I/O
/// must arrange to wake or periodically check this token.
#[derive(Clone, Default)]
pub struct DecodeContext(Arc<Cancellation>);

#[derive(Default)]
struct Cancellation {
    cancelled: Mutex<bool>,
    changed: Condvar,
}

impl DecodeContext {
    pub fn cancelled(&self) -> bool {
        *self.0.cancelled.lock().unwrap()
    }

    pub fn wait_cancelled(&self) {
        drop(
            self.0
                .changed
                .wait_while(self.0.cancelled.lock().unwrap(), |cancel| !*cancel)
                .unwrap(),
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn cancel(&self) {
        *self.0.cancelled.lock().unwrap() = true;
        self.0.changed.notify_all();
    }
}

/// A frame source is owned exclusively by a single decoder thread after
/// construction. EOF is `Ok(None)`. Frames are transferred by ownership.
pub trait FrameDecoder: Send + 'static {
    type Image: Send + Sync + 'static;
    fn next(&mut self, context: &DecodeContext) -> DecodeResult<Option<VideoFrame<Self::Image>>>;
    fn rewind(&mut self, context: &DecodeContext) -> DecodeResult<()>;

    /// Move to the frame at or before the target and return its start time.
    /// Sequential sources rewind, then the player scans to the target.
    fn seek(&mut self, _target: Duration, context: &DecodeContext) -> DecodeResult<Duration> {
        self.rewind(context)?;
        Ok(Duration::ZERO)
    }
    fn duration(&self) -> Option<Duration> {
        None
    }
}

struct Timed<T> {
    frame: Arc<VideoFrame<T>>,
    start: Duration,
    wrapped: bool,
}

impl<T> Timed<T> {
    fn end(&self) -> Duration {
        self.start.saturating_add(self.frame.duration)
    }
}

impl<T> Clone for Timed<T> {
    fn clone(&self) -> Self {
        Self {
            frame: self.frame.clone(),
            start: self.start,
            wrapped: self.wrapped,
        }
    }
}

enum Packet<T> {
    Frame(Timed<T>),
    End,
    #[cfg(not(target_arch = "wasm32"))]
    Error(FramePlayerError),
}
