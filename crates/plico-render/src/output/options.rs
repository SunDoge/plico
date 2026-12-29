use super::Codec;
use snafu::Snafu;
use std::{path::PathBuf, time::Duration};

/// Select which frames a sink receives, with optional progress callbacks.
#[derive(Default)]
pub struct FrameOptions {
    pub from: u64,
    /// Exclusive upper bound. Defaults to the composition's frame count.
    pub to: Option<u64>,
    pub progress: Option<Box<dyn FnMut(Progress)>>,
    pub cancellation: crate::Cancellation,
}

impl FrameOptions {
    pub(crate) fn span(&self, frames: u64) -> Result<std::ops::Range<u64>, Error> {
        let from = self.from;
        let to = self.to.unwrap_or(frames);
        if from >= to || to > frames {
            return Err(Error::InvalidRange { from, to, frames });
        }
        Ok(from..to)
    }
}

/// Backend that compresses and multiplexes the video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoder {
    /// Use the FFmpeg executable selected by VideoOptions.
    #[default]
    Ffmpeg,
    /// Use the platform media framework. Linux requires the linux-gstreamer feature.
    System,
}

/// Encode a frame range to a compressed video file.
#[derive(Default)]
pub struct VideoOptions {
    /// Encode every frame. Linux system encoding otherwise combines identical frames.
    pub constant_rate: bool,
    pub encoder: Encoder,
    pub frames: FrameOptions,
    pub codec: Codec,
    pub bitrate: Option<u64>,
    /// Audio encoding rate in bits/s. Defaults to 192 kbps.
    pub audio_bitrate: Option<u64>,
    pub ffmpeg: Option<PathBuf>,
    pub overwrite: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub frame: u64,
    pub done: u64,
    pub frames: u64,
    pub elapsed: Duration,
    pub renderer: Option<String>,
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("export cancelled"))]
    Cancelled,
    #[snafu(display("unsupported encoder: {message}"))]
    UnsupportedEncoder { message: String },
    #[snafu(display("invalid video format: {message}"))]
    VideoFormat { message: String },
    #[snafu(display("system encoder: {message}"))]
    SystemEncoder { message: String },
    #[snafu(display("invalid composition: {message}"))]
    InvalidComposition { message: String },
    #[snafu(display("invalid frame range {from}..{to} for {frames} frames"))]
    InvalidRange { from: u64, to: u64, frames: u64 },
    #[snafu(display("capture failed: {source}"))]
    Capture { source: plico_desktop::CaptureError },
    #[snafu(display("composition clock failed: {source}"))]
    Clock { source: plico::ClockError },
    #[snafu(display("{operation} failed for {}: {source}", path.display()))]
    Io {
        operation: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("image pattern must contain one %d or %0Nd placeholder"))]
    ImagePattern,
    #[snafu(display("image sequence files must end in .png, .jpg, or .jpeg"))]
    ImageFormat,
    #[snafu(display("JPEG quality must be in 1..=100, or zero for the default of 90"))]
    ImageQuality,
    #[snafu(display("could not start image encoder: {source}"))]
    ImageWorker { source: std::io::Error },
    #[snafu(display("encoding {} failed: {source}", path.display()))]
    ImageEncode {
        path: PathBuf,
        source: image::ImageError,
    },
    #[snafu(display("output already exists: {}", path.display()))]
    OutputExists { path: PathBuf },
    #[snafu(display("ffmpeg failed: {message}"))]
    Ffmpeg { message: String },
}

impl Error {
    pub(crate) fn io<'a>(
        operation: &'static str,
        path: &'a std::path::Path,
    ) -> impl Fn(std::io::Error) -> Self + Copy + 'a {
        move |source| Self::Io {
            operation,
            path: path.to_owned(),
            source,
        }
    }
    #[cold]
    pub(crate) fn composition(message: impl Into<String>) -> Self {
        Self::InvalidComposition {
            message: message.into(),
        }
    }
}
