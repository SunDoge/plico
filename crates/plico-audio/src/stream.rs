//! Decode-ahead stream adapted from MyGO audio/source.go at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
mod worker;

use crate::{Decoder, Error, Result};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex},
};

const BATCH: usize = 2048;
const MAX_BUFFER_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Loop {
    start: u64,
    end: Option<u64>,
}

struct Buffer {
    samples: VecDeque<f32>,
    frame: u64,
    generation: u64,
    seek: Option<u64>,
    looping: Option<Loop>,
    wrap: bool,
    eof: bool,
    full: bool,
    closed: bool,
}

struct Shared {
    buffer: Mutex<Buffer>,
    wake: Condvar,
    limit: usize,
    channels: usize,
}

/// A bounded PCM stream with its own decoder thread. The decoder starts at frame zero.
/// The consumer never blocks on decoding and receives at most two interleaved channels.
pub struct Stream {
    shared: Arc<Shared>,
    sample_rate: u32,
    frame_count: Option<u64>,
}

impl Stream {
    /// The PCM queue and scratch buffer together may use up to 64 MiB.
    pub fn new(decoder: impl Decoder + Send + 'static) -> Result<Self> {
        let channels = usize::from(decoder.channels());
        let sample_rate = decoder.sample_rate();
        let frame_count = decoder.frame_count();
        if channels == 0 || sample_rate == 0 {
            return Err(Error::Invalid {
                reason: "empty audio format",
            });
        }
        let keep = channels.min(2);
        let limit = (sample_rate as usize)
            .max(4 * BATCH)
            .checked_mul(keep)
            .ok_or(Error::Invalid {
                reason: "stream buffer too large",
            })?;
        let batch_samples = BATCH * channels;
        if limit.saturating_add(batch_samples) > MAX_BUFFER_BYTES / size_of::<f32>() {
            return Err(Error::Invalid {
                reason: "stream buffers exceed 64 MiB",
            });
        }
        let mut decoded = Vec::new();
        decoded
            .try_reserve_exact(batch_samples)
            .map_err(|_| Error::Invalid {
                reason: "cannot allocate stream decode buffer",
            })?;
        decoded.resize(batch_samples, 0.);
        let mut samples = VecDeque::new();
        samples
            .try_reserve_exact(limit)
            .map_err(|_| Error::Invalid {
                reason: "stream buffer too large",
            })?;
        let shared = Arc::new(Shared {
            buffer: Mutex::new(Buffer {
                samples,
                frame: 0,
                generation: 0,
                seek: None,
                looping: None,
                wrap: false,
                eof: false,
                full: false,
                closed: false,
            }),
            wake: Condvar::new(),
            limit,
            channels: keep,
        });
        let reader = shared.clone();
        std::thread::Builder::new()
            .name("plico-audio-decode".into())
            .spawn(move || worker::run(&reader, decoder, channels, &mut decoded))?;
        Ok(Self {
            shared,
            sample_rate,
            frame_count,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    pub fn frame_count(&self) -> Option<u64> {
        self.frame_count
    }
    pub fn channels(&self) -> u16 {
        self.shared.channels as u16
    }

    /// Returns (whole frames copied, ended). A short read with ended=false is a
    /// temporary underrun. The unfilled tail of the output remains untouched.
    pub fn read(&self, dst: &mut [f32]) -> (usize, bool) {
        let Ok(mut b) = self.shared.buffer.try_lock() else {
            return (0, false);
        };
        if b.closed {
            return (0, true);
        }
        let ch = self.shared.channels;
        let want = dst.len() / ch * ch;
        let count = want.min(b.samples.len());
        let (front, back) = b.samples.as_slices();
        let first = count.min(front.len());
        dst[..first].copy_from_slice(&front[..first]);
        dst[first..count].copy_from_slice(&back[..count - first]);
        b.samples.drain(..count);
        if b.full && self.shared.limit - b.samples.len() >= self.shared.limit / 4 {
            b.full = false;
            self.shared.wake.notify_one();
        }
        (
            count / ch,
            count < want && b.eof && b.looping.is_none() && b.seek.is_none(),
        )
    }

    /// Discard queued PCM immediately. A decode already in progress cannot
    /// publish its old samples after this call.
    pub fn seek_frame(&self, frame: u64) {
        let mut b = self.shared.buffer.lock().unwrap();
        if b.closed {
            return;
        }
        b.samples.clear();
        b.seek = Some(frame);
        b.generation = b.generation.wrapping_add(1);
        b.wrap = false;
        b.eof = false;
        b.full = false;
        self.shared.wake.notify_one();
    }

    /// Loop [start, end), retaining the intro on the first pass. None means EOF.
    /// Changes apply after the PCM already buffered. Empty ranges loop the whole sound.
    pub fn set_loop(&self, enabled: bool, start: u64, end: Option<u64>) {
        let limit = self.frame_count.unwrap_or(u64::MAX);
        let start = start.min(limit);
        let end = end.map(|n| n.min(limit));
        let looping = enabled.then_some(if end.is_some_and(|end| end <= start) {
            Loop {
                start: 0,
                end: None,
            }
        } else {
            Loop { start, end }
        });
        let mut b = self.shared.buffer.lock().unwrap();
        if b.closed || b.looping == looping {
            return;
        }
        if b.wrap {
            // The worker may already be seeking outside the lock. Restore the
            // logical boundary when looping is disabled or its start changes.
            b.generation = b.generation.wrapping_add(1);
            b.seek = Some(b.frame);
            b.eof = false;
            b.wrap = false;
        }
        b.looping = looping;
        self.shared.wake.notify_one();
    }

    /// Stop accepting PCM and wake the worker. The decoder is dropped after
    /// any outstanding I/O returns. Closing twice is harmless.
    pub fn close(&self) {
        let mut b = self.shared.buffer.lock().unwrap();
        b.closed = true;
        b.samples.clear();
        self.shared.wake.notify_one();
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.close();
    }
}
