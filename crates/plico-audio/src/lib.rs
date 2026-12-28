//! Host-independent PCM and waveform processing. Adapted from MyGO audio at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
pub mod capture;
mod stream;
pub use stream::Stream;
#[cfg(feature = "codecs")]
mod codecs;
#[cfg(feature = "codecs")]
pub use codecs::CompressedDecoder;
mod formats;
mod open;
#[cfg(all(
    feature = "output",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub mod output;
pub use formats::{AudioReader, register_format};
pub use open::{open_decoder, open_decoder_with_format};
mod memory;
pub use memory::SoundReader;
mod peaks;
mod player;
pub use player::{EndSubscription, OUTPUT_RATE, Player, mix, mix_with_latency};
mod resample;
pub use resample::{MAX_RESAMPLE_REACH, Resampler};
mod wav;
mod write;
pub use peaks::{Peak, read_peaks};
pub use wav::WavDecoder;

use snafu::Snafu;
use std::{io, time::Duration};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("unknown audio format"))]
    UnknownFormat,
    #[snafu(display("could not open {name} audio: {source}"))]
    Format {
        name: &'static str,
        source: Box<Error>,
    },
    #[snafu(display("audio I/O: {source}"))]
    Io { source: io::Error },
    #[snafu(display("invalid audio: {reason}"))]
    Invalid { reason: &'static str },
}

impl Error {
    #[cold]
    pub(crate) fn invalid(reason: &'static str) -> Self {
        Self::Invalid { reason }
    }
}

impl From<io::Error> for Error {
    fn from(source: io::Error) -> Self {
        Self::Io { source }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Interleaved samples. A nonempty destination that can hold a frame receives
/// whole frames, with a zero sample count indicating end of stream.
pub trait Decoder {
    fn channels(&self) -> u16;
    fn sample_rate(&self) -> u32;
    fn frame_count(&self) -> Option<u64>;
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize>;
    fn seek_frame(&mut self, frame: u64) -> Result<()>;
}

/// Consume complete frames from the current position in bounded batches.
fn visit_samples(
    decoder: &mut (impl Decoder + ?Sized),
    mut visit: impl FnMut(&[f32]),
) -> Result<()> {
    let ch = usize::from(decoder.channels());
    if ch == 0 || decoder.sample_rate() == 0 {
        return Err(Error::invalid("empty audio format"));
    }
    let mut samples = vec![0.; (4096 / ch).max(1) * ch];
    loop {
        let count = decoder.read_samples(&mut samples)?;
        if count == 0 {
            return Ok(());
        }
        if count > samples.len() || !count.is_multiple_of(ch) {
            return Err(Error::invalid("invalid decoded sample count"));
        }
        visit(&samples[..count]);
    }
}

/// An immutable mono or stereo sound with interleaved samples.
pub struct Sound {
    sample_rate: u32,
    channels: u16,
    samples: Vec<f32>,
}

impl Sound {
    pub fn new(sample_rate: u32, channels: u16, mut samples: Vec<f32>) -> Result<Self> {
        if !matches!(channels, 1 | 2) || sample_rate == 0 {
            return Err(Error::invalid(
                "a sound needs mono or stereo samples and a positive sample rate",
            ));
        }
        let ch = usize::from(channels);
        samples.truncate(samples.len() / ch * ch);
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }

    /// Read to EOF, retaining the first two channels of multichannel sources.
    pub fn read(decoder: &mut (impl Decoder + ?Sized)) -> Result<Self> {
        // Like MyGO's ReadSound, use the frame count as a bounded hint. A
        // decoder may report the full stream length even when already seeked.
        const MAX_RESERVED_FRAMES: u64 = 1 << 24;
        let ch = usize::from(decoder.channels());
        let kept = ch.min(2);
        let reserve = decoder.frame_count().unwrap_or(0).min(MAX_RESERVED_FRAMES) as usize * kept;
        let mut samples = Vec::new();
        visit_samples(decoder, |batch| {
            if samples.is_empty() {
                let _ = samples.try_reserve_exact(reserve);
            }
            if kept == ch {
                samples.extend_from_slice(batch);
            } else {
                for frame in batch.chunks_exact(ch) {
                    samples.extend_from_slice(&frame[..kept]);
                }
            }
        })?;
        if samples.capacity() / 2 > samples.len() {
            samples.shrink_to_fit();
        }
        Self::new(decoder.sample_rate(), kept as u16, samples)
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
    pub fn channels(&self) -> u16 {
        self.channels
    }
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    pub fn duration(&self) -> Duration {
        let frames = (self.samples.len() / usize::from(self.channels)) as u64;
        let rate = u64::from(self.sample_rate);
        Duration::new(
            frames / rate,
            ((frames % rate) * 1_000_000_000 / rate) as u32,
        )
    }
}
