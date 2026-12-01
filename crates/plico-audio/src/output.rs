//! Native desktop playback through CPAL. See the `play-tone` example.
//! The host owns the output lifetime and decides when to reopen a lost device.
mod convert;
use crate::{OUTPUT_RATE, Player, mix};
use convert::Converter;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use snafu::Snafu;
use std::sync::{Arc, Mutex};

#[derive(Debug, Snafu)]
pub enum OutputError {
    #[snafu(display("no default audio output device"))]
    NoDevice,
    #[snafu(display("no usable PCM output configuration"))]
    UnsupportedConfig,
    #[snafu(display("audio output: {source}"))]
    Device { source: cpal::Error },
}

impl From<cpal::Error> for OutputError {
    fn from(source: cpal::Error) -> Self {
        Self::Device { source }
    }
}

struct Playback {
    players: Vec<Player>,
    converter: Converter,
}

/// A default output device and its players. Device callbacks mix all players at
/// 48 kHz and convert to the selected device configuration.
pub struct AudioOutput {
    device: cpal::Device,
    config: cpal::SupportedStreamConfig,
    playback: Arc<Mutex<Playback>>,
    error: Arc<Mutex<Option<cpal::Error>>>,
    stream: Option<cpal::Stream>,
}

impl AudioOutput {
    pub fn open_default(players: Vec<Player>) -> Result<Self, OutputError> {
        let (device, config) = default_device()?;
        Ok(Self {
            playback: Arc::new(Mutex::new(Playback {
                players,
                converter: Converter::new(config.sample_rate()),
            })),
            device,
            config,
            error: Arc::default(),
            stream: None,
        })
    }

    /// Close the old stream, select the current default device, and resume the
    /// same players. A failure leaves playback stopped and can be retried.
    pub fn reopen_default(&mut self) -> Result<(), OutputError> {
        self.stop();
        let (device, config) = default_device()?;
        if config.sample_rate() != self.sample_rate() {
            self.playback
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .converter = Converter::new(config.sample_rate());
        }
        self.device = device;
        self.config = config;
        self.start()
    }

    pub fn sample_rate(&self) -> u32 {
        self.config.sample_rate()
    }
    pub fn channels(&self) -> u16 {
        self.config.channels()
    }

    /// Edit players between audio blocks. Keep edits short; the audio callback
    /// emits silence when this lock is busy.
    pub fn with_players<R>(&self, edit: impl FnOnce(&mut Vec<Player>) -> R) -> R {
        let mut playback = self.playback.lock().unwrap_or_else(|p| p.into_inner());
        edit(&mut playback.players)
    }

    /// Start the device, retaining voice positions across stop/start cycles.
    pub fn start(&mut self) -> Result<(), OutputError> {
        if self.stream.is_some() {
            return Ok(());
        }
        let stream = match self.config.sample_format() {
            SampleFormat::I8 => self.build::<i8>(),
            SampleFormat::I16 => self.build::<i16>(),
            SampleFormat::I24 => self.build::<cpal::I24>(),
            SampleFormat::I32 => self.build::<i32>(),
            SampleFormat::I64 => self.build::<i64>(),
            SampleFormat::U8 => self.build::<u8>(),
            SampleFormat::U16 => self.build::<u16>(),
            SampleFormat::U24 => self.build::<cpal::U24>(),
            SampleFormat::U32 => self.build::<u32>(),
            SampleFormat::U64 => self.build::<u64>(),
            SampleFormat::F32 => self.build::<f32>(),
            SampleFormat::F64 => self.build::<f64>(),
            _ => return Err(OutputError::UnsupportedConfig),
        }?;
        stream.play()?;
        self.stream = Some(stream);
        Ok(())
    }

    /// Close the native stream and release its playback callback.
    pub fn stop(&mut self) {
        self.stream.take();
    }

    /// Take the most recent asynchronous backend error, including underruns or
    /// disconnection. After device loss, open the new default device explicitly.
    pub fn take_error(&self) -> Option<OutputError> {
        self.error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
            .map(Into::into)
    }

    fn build<T: SizedSample + FromSample<f32>>(&self) -> Result<cpal::Stream, cpal::Error> {
        let playback = self.playback.clone();
        let error = self.error.clone();
        let channels = usize::from(self.channels());
        self.device.build_output_stream(
            self.config.into(),
            move |dst: &mut [T], _| {
                if let Ok(mut guard) = playback.try_lock() {
                    let Playback { converter, players } = &mut *guard;
                    converter.fill(dst, channels, |block| {
                        mix(block, players.iter_mut(), 1.);
                    });
                } else {
                    dst.fill(T::EQUILIBRIUM);
                }
            },
            move |err| *error.lock().unwrap_or_else(|p| p.into_inner()) = Some(err),
            None,
        )
    }
}

fn default_device() -> Result<(cpal::Device, cpal::SupportedStreamConfig), OutputError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(OutputError::NoDevice)?;
    let default = device.default_output_config()?;
    let config = if default.channels() == 2
        && default.sample_rate() == OUTPUT_RATE
        && !default.sample_format().is_dsd()
    {
        default
    } else {
        device
            .supported_output_configs()?
            .filter(|c| c.channels() == 2 && !c.sample_format().is_dsd())
            .filter_map(|c| c.try_with_sample_rate(OUTPUT_RATE))
            .max_by_key(|c| {
                (
                    c.sample_format() == default.sample_format(),
                    c.sample_format() == SampleFormat::F32,
                )
            })
            .unwrap_or(default)
    };
    if config.channels() == 0 || config.sample_rate() == 0 || config.sample_format().is_dsd() {
        return Err(OutputError::UnsupportedConfig);
    }
    Ok((device, config))
}
