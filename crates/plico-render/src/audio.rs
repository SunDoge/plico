// Offline audio follows MyGO plugins/render/audio.go at 2b2ff53d (MIT).
mod track;
use crate::Frame;
use plico_audio::{OUTPUT_RATE, Resampler, Sound};
use std::{
    collections::HashMap,
    fmt,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::Duration,
};
pub(crate) use track::Track;

#[derive(Clone, Copy, Debug, Default)]
pub struct AudioOptions {
    /// Gain at the end of this frame. Zero selects the default gain of one (MyGO convention).
    pub volume: f64,
    /// Trim the beginning of the sound; repeated playback also starts here.
    pub start: Duration,
    pub looping: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Recording<'a> {
    absolute: i64,
    plays: &'a Mutex<Vec<Play>>,
}
impl<'a> Recording<'a> {
    pub fn new(absolute: i64, plays: &'a Mutex<Vec<Play>>) -> Self {
        Self { absolute, plays }
    }
}
impl fmt::Debug for Recording<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Recording").field(&self.absolute).finish()
    }
}
impl PartialEq for Recording<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.absolute == other.absolute && std::ptr::eq(self.plays, other.plays)
    }
}

impl Frame<'_> {
    /// Declare a sound at the local time of this sequence. Only video exports collect it.
    pub fn audio(self, sound: &Arc<Sound>, options: AudioOptions) {
        let Some(rec) = self.recording else { return };
        if self.index < 0 {
            return;
        }
        let volume = if options.volume == 0. {
            1.
        } else {
            options.volume
        };
        assert!(
            volume.is_finite() && volume >= 0.,
            "audio gain must be finite and nonnegative"
        );
        rec.plays.lock().unwrap().push(Play {
            voice: Voice {
                sound: sound.clone(),
                origin: rec.absolute - self.index,
                start: options.start,
            },
            volume,
            looping: options.looping,
        });
    }
}

#[derive(Clone)]
struct Voice {
    sound: Arc<Sound>,
    origin: i64,
    start: Duration,
}
impl PartialEq for Voice {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sound, &other.sound)
            && self.origin == other.origin
            && self.start == other.start
    }
}
impl Eq for Voice {}
impl Hash for Voice {
    fn hash<H: Hasher>(&self, h: &mut H) {
        Arc::as_ptr(&self.sound).hash(h);
        self.origin.hash(h);
        self.start.hash(h);
    }
}
pub(crate) struct Play {
    voice: Voice,
    volume: f64,
    looping: bool,
}

struct Mixer {
    num: u64,
    den: u64,
    volumes: HashMap<Voice, f64>,
    next: HashMap<Voice, f64>,
    filters: HashMap<u32, Resampler>,
    samples: Vec<f32>,
}
impl Mixer {
    fn new(num: u64, den: u64) -> Self {
        Self {
            num,
            den,
            volumes: HashMap::default(),
            next: HashMap::default(),
            filters: HashMap::default(),
            samples: Vec::new(),
        }
    }
    fn sample_at(&self, i: u64) -> u128 {
        u128::from(i) * u128::from(OUTPUT_RATE) * u128::from(self.den) / u128::from(self.num)
    }
    fn frame(&mut self, index: u64, plays: &[Play]) -> &[f32] {
        let first = self.sample_at(index);
        let count = (self.sample_at(index + 1) - first) as usize;
        self.samples.clear();
        self.samples.resize(2 * count, 0.);
        self.next.clear();
        for play in plays {
            if self.next.contains_key(&play.voice) {
                continue;
            }
            self.next.insert(play.voice.clone(), play.volume);
            let prior = self
                .volumes
                .get(&play.voice)
                .copied()
                .unwrap_or(play.volume);
            let sound = &play.voice.sound;
            let rate = sound.sample_rate();
            let step = f64::from(rate) / f64::from(OUTPUT_RATE);
            let filter = self
                .filters
                .entry(rate)
                .or_insert_with(|| Resampler::new(step).expect("Sound has a positive sample rate"));
            let mut start = play.voice.start.as_secs_f64() * f64::from(rate);
            // Duration is quantized in nanoseconds. Recover an exact source-frame trim
            // when it differs by at most half a nanosecond, including at loop seams.
            if (start - start.round()).abs() <= 0.5e-9 * f64::from(rate) {
                start = start.round();
            }
            let initial = start
                + (first as f64 / f64::from(OUTPUT_RATE)
                    - play.voice.origin as f64 * self.den as f64 / self.num as f64)
                    * f64::from(rate);
            let channels = usize::from(sound.channels());
            let length = (sound.samples().len() / channels) as f64;
            for (k, out) in self.samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let mut p = initial + k as f64 * step;
                if p >= length {
                    if !play.looping || length <= start {
                        break;
                    }
                    p = start + (p - start) % (length - start);
                }
                if p < 0. {
                    continue;
                }
                if (p - p.round()).abs() < 1e-6 {
                    p = p.round();
                }
                let at = p.floor() as i64;
                let sample = filter.sample(p - p.floor(), |offset| {
                    let Ok(i) = usize::try_from(at + i64::from(offset)) else {
                        return [0.; 2];
                    };
                    let Some(frame) = sound.samples().chunks_exact(channels).nth(i) else {
                        return [0.; 2];
                    };
                    [frame[0], frame[channels - 1]]
                });
                let volume = (prior + (play.volume - prior) * (k + 1) as f64 / count as f64) as f32;
                out[0] += sample[0] * volume;
                out[1] += sample[1] * volume;
            }
        }
        for x in &mut self.samples {
            *x = x.clamp(-1., 1.);
        }
        std::mem::swap(&mut self.volumes, &mut self.next);
        &self.samples
    }
}

#[cfg(test)]
mod tests;
