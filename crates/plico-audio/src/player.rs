//! Block mixer for hosts and deterministic rendering. Ported from MyGO
//! audio/{audio,mixer,source}.go (MIT, 2b2ff53d).
mod end;
mod gain;
mod timeline;
pub use end::EndSubscription;
mod render;
pub use render::{mix, mix_with_latency};
mod source;
mod stretch;
use crate::{Resampler, Sound, Stream};
use gain::Gain;
use source::Source;
use std::{sync::Arc, time::Duration};

/// The MyGO mixer renders 48 kHz stereo; the host submits these frames to its device.
pub const OUTPUT_RATE: u32 = 48_000;
const RING: usize = 2 * crate::MAX_RESAMPLE_REACH;

pub struct Player {
    source: Source,
    timeline: timeline::Timeline,
    listeners: end::EndListeners,
    channels: usize,
    rate: u32,
    length: Option<u64>,
    gain: Gain,
    volume: f32,
    pan: f32,
    speed: f64,
    resampler: Resampler,
    preserves_pitch: bool,
    stretch: Option<stretch::Stretch>,
    active: bool,
    playing: bool,
    snap: bool,
    ended: bool,
    looping: bool,
    start: u64,
    end: Option<u64>,
    frame: u64,
    phase: f64,
    head: u64,
    source_end: Option<u64>,
    ring: Box<[[f32; 2]; RING]>,
    input: [f32; 512],
    input_at: usize,
    input_end: usize,
}

impl Player {
    pub fn from_sound(sound: Arc<Sound>) -> Self {
        let ch = sound.channels();
        let rate = sound.sample_rate();
        let length = Some((sound.samples().len() / usize::from(ch)) as u64);
        Self::new(Source::Clip { sound, offset: 0 }, rate, ch, length)
    }

    pub fn from_stream(stream: Stream) -> Self {
        let rate = stream.sample_rate();
        let ch = stream.channels();
        let length = stream.frame_count();
        Self::new(Source::Stream(stream), rate, ch, length)
    }

    fn new(source: Source, rate: u32, ch: u16, length: Option<u64>) -> Self {
        Self {
            source,
            timeline: Default::default(),
            listeners: Default::default(),
            rate,
            channels: usize::from(ch),
            length,
            volume: 1.,
            pan: 0.,
            speed: 1.,
            resampler: Resampler::new(f64::from(rate) / f64::from(OUTPUT_RATE))
                .expect("positive sample rate"),
            preserves_pitch: false,
            stretch: None,
            gain: Gain::default(),
            playing: false,
            active: false,
            snap: false,
            ended: false,
            looping: false,
            start: 0,
            end: None,
            frame: 0,
            phase: 0.,
            head: 0,
            source_end: None,
            ring: Box::new([[0.; 2]; RING]),
            input: [0.; 512],
            input_at: 0,
            input_end: 0,
        }
    }

    pub fn play(&mut self) {
        if self.playing {
            return;
        }
        if self.ended {
            self.seek(Duration::ZERO);
        }
        if !self.active {
            self.snap = self.head == 0;
            if !self.snap {
                self.gain = Gain::default();
            }
            self.active = true;
        }
        self.playing = true;
    }
    pub fn pause(&mut self) {
        self.playing = false;
    }
    pub fn stop(&mut self) {
        self.pause();
        self.seek(Duration::ZERO);
    }
    pub fn playing(&self) -> bool {
        self.playing
    }
    pub fn set_volume(&mut self, gain: f32) {
        if gain.is_finite() {
            self.volume = gain.max(0.);
        }
    }
    pub fn volume(&self) -> f32 {
        self.volume
    }
    pub fn set_pan(&mut self, pan: f32) {
        if pan.is_finite() {
            self.pan = pan.clamp(-1., 1.);
        }
    }
    pub fn pan(&self) -> f32 {
        self.pan
    }
    pub fn set_speed(&mut self, speed: f64) {
        if speed.is_finite() && speed > 0. {
            let speed = speed.min(16.);
            let step = self.resample_step(speed, self.preserves_pitch);
            if self.resampler.set_step(step).is_ok() {
                self.speed = speed;
            }
        }
    }
    pub fn speed(&self) -> f64 {
        self.speed
    }
    fn resample_step(&self, speed: f64, preserves_pitch: bool) -> f64 {
        f64::from(self.rate) / f64::from(OUTPUT_RATE) * if preserves_pitch { 1. } else { speed }
    }

    /// Change playback speed independently of pitch. Enabling this for the
    /// first time allocates the overlap/search buffers outside the render loop.
    pub fn set_preserves_pitch(&mut self, enabled: bool) -> crate::Result<()> {
        if enabled && self.stretch.is_none() {
            let mut stretch = stretch::Stretch::new(self.rate, self.channels)?;
            stretch.reset(self.head, true, &self.input[self.input_at..self.input_end]);
            stretch.seed(self.frame, self.head);
            self.input_at = self.input_end;
            self.stretch = Some(stretch);
        }
        self.resampler
            .set_step(self.resample_step(self.speed, enabled))?;
        self.preserves_pitch = enabled;
        Ok(())
    }

    pub fn preserves_pitch(&self) -> bool {
        self.preserves_pitch
    }

    fn frame_at(&self, time: Duration) -> u64 {
        let frames = (time.as_secs_f64() * f64::from(self.rate)).round() as u64;
        self.length.map_or(frames, |len| len.min(frames))
    }
    pub fn seek(&mut self, time: Duration) {
        let frame = self.frame_at(time);
        self.timeline.seek();
        self.source.seek(frame);
        self.frame = frame;
        self.head = frame;
        self.phase = 0.;
        self.source_end = None;
        self.ended = false;
        self.ring.fill([0.; 2]);
        self.input_at = 0;
        self.input_end = 0;
        if let Some(st) = &mut self.stretch {
            st.reset(frame, self.preserves_pitch, &[]);
        }
    }
    /// Loop the selected frames after playing the intro once. An absent end uses EOF.
    pub fn set_loop_range(&mut self, start: Duration, end: Option<Duration>) {
        self.start = self.frame_at(start);
        self.end = end.filter(|e| !e.is_zero()).map(|e| self.frame_at(e));
        if self.end.is_some_and(|end| end <= self.start) || self.length == Some(self.start) {
            self.start = 0;
            self.end = None;
        }
        self.set_loop(true);
    }
    pub fn set_loop(&mut self, enabled: bool) {
        self.looping = enabled;
        self.source.set_loop(enabled, self.start, self.end);
    }
    /// Subscribe to natural playback endings, once for each play to EOF.
    /// Listeners run independently on their own threads, in order for each listener.
    pub fn on_end(
        &mut self,
        callback: impl FnMut() + Send + 'static,
    ) -> crate::Result<EndSubscription> {
        self.listeners.subscribe(callback)
    }

    /// Position in the original source that has reached the output device.
    pub fn position(&self) -> Duration {
        self.position_at(self.timeline.position(self.source_position()))
    }

    /// The output device dropped its queue, for example when it was reopened.
    pub fn discard_output_latency(&mut self) {
        self.timeline.discard();
    }

    /// Next source time in the rendered output, before host/device latency.
    pub fn mixed_position(&self) -> Duration {
        self.position_at(self.source_position())
    }

    fn source_position(&self) -> f64 {
        self.stretch
            .as_ref()
            .map_or(self.frame as f64 + self.phase, |st| {
                st.position(self.frame, self.phase)
            })
    }
    fn position_at(&self, mut frame: f64) -> Duration {
        if self.looping
            && let Some(end) = self.end.or(self.length)
            && end > self.start
            && frame >= end as f64
        {
            frame = self.start as f64 + (frame - self.start as f64) % (end - self.start) as f64;
        } else if let Some(length) = self.length {
            frame = frame.min(length as f64);
        }
        Duration::try_from_secs_f64(frame / f64::from(self.rate)).unwrap_or(Duration::MAX)
    }
}
