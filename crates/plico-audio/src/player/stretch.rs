//! MyGO audio/stretch.go at 2b2ff53d (licenses/MyGo-MIT.txt). WSOLA joins
//! two-hop segments using a Hann crossfade, leaving pitch independent of speed.
mod input;
mod search;
use super::RING;
use crate::{Error, Result};
use input::Input;
use search::Search;

pub(super) struct Stretch {
    channels: usize,
    hop: usize,
    delta: u64,
    window: Vec<f32>,
    tail: Vec<f32>,
    output: Vec<f32>,
    offset: usize,
    input: Input,
    search: Search,
    natural: Option<u64>,
    analysis: f64,
    done: bool,
    on: bool,
    origin: f64,
    stride: f64,
    next: f64,
    tags: Box<[f64; RING]>,
    batch_origin: f64,
}

impl Stretch {
    pub fn new(rate: u32, ch: usize) -> Result<Self> {
        let hop = (rate as usize / 64).max(16);
        let delta = (rate as usize / 96).max(8);
        let size = (2 * delta + 2 * hop + 1).max(256);
        let floats = (size + 2 * hop) * ch + 2 * delta + 3 * hop + 1;
        if floats > 64 * 1024 * 1024 / size_of::<f32>() {
            return Err(Error::Invalid {
                reason: "time stretch buffers exceed 64 MiB",
            });
        }
        let window = (0..hop)
            .map(|j| {
                (std::f64::consts::FRAC_PI_2 * (j as f64 + 0.5) / hop as f64)
                    .sin()
                    .powi(2) as f32
            })
            .collect();
        Ok(Self {
            channels: ch,
            hop,
            delta: delta as u64,
            window,
            tail: vec![0.; hop * ch],
            output: vec![0.; hop * ch],
            offset: hop,
            input: Input::new(size, ch),
            search: Search::new(hop, delta, rate),
            natural: None,
            analysis: 0.,
            done: false,
            on: true,
            origin: 0.,
            stride: 1.,
            next: 0.,
            tags: Box::new([0.; RING]),
            batch_origin: 0.,
        })
    }

    pub fn reset(&mut self, frame: u64, on: bool, pending: &[f32]) {
        self.input.reset(frame, pending);
        self.natural = None;
        self.analysis = frame as f64;
        self.next = frame as f64;
        self.on = on;
        self.done = false;
        self.offset = self.hop;
        self.seed(frame, frame.saturating_add(2));
    }
    pub fn seed(&mut self, start: u64, end: u64) {
        for i in start..end {
            self.tags[i as usize % RING] = i as f64;
        }
    }
    pub fn tag(&mut self, frame: u64, offset: Option<usize>) {
        self.tags[frame as usize % RING] =
            offset.map_or(self.next, |n| self.batch_origin + n as f64 * self.stride);
    }
    pub fn position(&self, frame: u64, phase: f64) -> f64 {
        let a = self.tags[frame as usize % RING];
        let b = self.tags[frame.wrapping_add(1) as usize % RING];
        (a + phase * (b - a)).max(0.)
    }
    pub fn read(
        &mut self,
        dst: &mut [f32],
        on: bool,
        speed: f64,
        mut read: impl FnMut(&mut [f32]) -> (usize, bool),
    ) -> (usize, bool) {
        if self.offset == self.hop {
            if self.done {
                return (0, true);
            }
            if on != self.on {
                if on {
                    self.analysis = self.input.base as f64;
                    self.natural = None;
                } else if let Some(to) = self.natural {
                    self.input.discard_before(to);
                }
                self.on = on;
            }
            if !self.on {
                self.batch_origin = self.input.base as f64;
                self.stride = 1.;
                let (n, ended) = self.input.pass(dst, &mut read);
                self.next = self.input.base as f64;
                return (n, ended);
            }
            if !self.step(speed, &mut read) {
                return (0, self.done);
            }
            self.offset = 0;
        }
        let n = (self.hop - self.offset).min(dst.len() / self.channels);
        self.batch_origin = self.origin + self.offset as f64 * self.stride;
        dst[..n * self.channels].copy_from_slice(
            &self.output[self.offset * self.channels..(self.offset + n) * self.channels],
        );
        self.offset += n;
        (n, false)
    }

    fn step(&mut self, speed: f64, read: &mut impl FnMut(&mut [f32]) -> (usize, bool)) -> bool {
        let a = self.analysis.round() as u64;
        let (lo, hi) = if self.natural.is_some() {
            let lo = a.saturating_sub(self.delta).max(self.input.base);
            (lo, a.saturating_add(self.delta).max(lo))
        } else {
            (a, a)
        };
        self.input.discard_before(lo);
        if !self
            .input
            .fill(hi.saturating_add(2 * self.hop as u64), read)
        {
            return false;
        }
        if let Some(end) = self.input.end
            && a >= end
        {
            self.done = true;
            self.next = end as f64;
            self.origin = self.next;
            self.stride = 0.;
            if self.natural.is_none() {
                return false;
            }
            for ((o, &t), w) in self.output.iter_mut().zip(&self.tail).zip(
                self.window
                    .iter()
                    .flat_map(|w| std::iter::repeat_n(1. - w, self.channels)),
            ) {
                *o = t * w;
            }
            return true;
        }
        let at = match self.natural {
            Some(n) if (lo..=hi).contains(&n) => n,
            Some(_) => {
                lo + self.search.best(
                    self.input.samples(),
                    &self.tail,
                    self.channels,
                    (hi - lo) as usize,
                ) as u64
            }
            None => lo,
        };
        let n = self.hop * self.channels;
        let input = &self.input.samples()[(at - self.input.base) as usize * self.channels..];
        if self.natural.is_none() || self.natural == Some(at) {
            self.output.copy_from_slice(&input[..n]);
        } else {
            for (j, (&w, frame)) in self
                .window
                .iter()
                .zip(self.output.chunks_exact_mut(self.channels))
                .enumerate()
            {
                for (k, o) in frame.iter_mut().enumerate() {
                    let i = j * self.channels + k;
                    *o = self.tail[i] + (input[i] - self.tail[i]) * w;
                }
            }
        }
        self.tail.copy_from_slice(&input[n..2 * n]);
        self.natural = Some(at.saturating_add(self.hop as u64));
        self.origin = self.analysis;
        self.analysis += self.hop as f64 * speed;
        self.next = self
            .input
            .end
            .map_or(self.analysis, |end| self.analysis.min(end as f64));
        self.stride = (self.next - self.origin).max(0.) / self.hop as f64;
        true
    }
}
