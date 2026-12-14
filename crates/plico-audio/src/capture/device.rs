use crate::{Error, Result, Sound};
use cpal::{
    SampleFormat,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

struct Queue {
    samples: Mutex<VecDeque<f32>>,
    capacity: usize,
    channels: usize,
    lost: AtomicU64,
    error: Mutex<Option<cpal::Error>>,
}
impl Queue {
    fn push<T: cpal::Sample>(&self, input: &[T])
    where
        f32: cpal::FromSample<T>,
    {
        let mut written = 0;
        if let Ok(mut buf) = self.samples.try_lock() {
            let n = input.len().min(self.capacity - buf.len());
            written = n - n % self.channels;
            buf.extend(input[..written].iter().map(|s| s.to_sample::<f32>()));
        }
        self.lost.fetch_add(
            ((input.len() - written) / self.channels) as u64,
            Ordering::Relaxed,
        );
    }
}

/// Bounded microphone stream. Drop to stop. Drain frequently on a non-audio
/// thread and use Sound::write_wav for export.
pub struct Microphone {
    stream: cpal::Stream,
    queue: Arc<Queue>,
    rate: u32,
}
impl Microphone {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(Error::Invalid {
                reason: "no default microphone",
            })?;
        let config = device
            .default_input_config()
            .map_err(std::io::Error::other)?;
        let rate = config.sample_rate();
        let channels = usize::from(config.channels());
        if !(1..=2).contains(&channels) || !(1..=768000).contains(&rate) {
            return Err(Error::Invalid {
                reason: "unsupported microphone format",
            });
        }
        let capacity = rate as usize * channels;
        let queue = Arc::new(Queue {
            samples: Mutex::new(VecDeque::with_capacity(capacity)),
            channels,
            capacity,
            lost: AtomicU64::new(0),
            error: Mutex::default(),
        });
        let sink = queue.clone();
        let error = queue.clone();
        let on_error = move |e| *error.error.lock().unwrap() = Some(e);
        let stream = match config.sample_format() {
            SampleFormat::F32 => device.build_input_stream(
                config.into(),
                move |buf: &[f32], _| sink.push(buf),
                on_error,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                config.into(),
                move |buf: &[i16], _| sink.push(buf),
                on_error,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                config.into(),
                move |buf: &[u16], _| sink.push(buf),
                on_error,
                None,
            ),
            SampleFormat::I32 => device.build_input_stream(
                config.into(),
                move |buf: &[i32], _| sink.push(buf),
                on_error,
                None,
            ),
            _ => {
                return Err(Error::Invalid {
                    reason: "unsupported microphone sample type",
                });
            }
        }
        .map_err(std::io::Error::other)?;
        stream.play().map_err(std::io::Error::other)?;
        Ok(Self {
            stream,
            queue,
            rate,
        })
    }
    pub fn dropped_frames(&self) -> u64 {
        self.queue.lost.load(Ordering::Relaxed)
    }
    pub fn drain(&mut self) -> Result<Sound> {
        if let Some(err) = self.queue.error.lock().unwrap().take() {
            return Err(std::io::Error::other(err).into());
        }
        let mut samples = Vec::with_capacity(self.queue.capacity);
        samples.extend(self.queue.samples.lock().unwrap().drain(..));
        Sound::new(self.rate, self.queue.channels as u16, samples)
    }
    pub fn stop(mut self) -> Result<Sound> {
        self.stream.pause().map_err(std::io::Error::other)?;
        self.drain()
    }
}
