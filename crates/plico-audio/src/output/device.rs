use super::convert::Converter;
use super::{
    OutputError, Shared,
    worker::{Command, Format, IdleFrames},
};
use crate::{OUTPUT_RATE, mix_with_latency};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::sync::{Arc, mpsc::Sender};

pub(super) fn open(
    shared: &Arc<Shared>,
    tx: &Sender<Command>,
    generation: u64,
) -> Result<(cpal::Stream, Format), OutputError> {
    let (device, config) = default_device()?;
    let stream = match config.sample_format() {
        SampleFormat::I8 => build::<i8>(&device, config, shared, tx, generation),
        SampleFormat::I16 => build::<i16>(&device, config, shared, tx, generation),
        SampleFormat::I24 => build::<cpal::I24>(&device, config, shared, tx, generation),
        SampleFormat::I32 => build::<i32>(&device, config, shared, tx, generation),
        SampleFormat::I64 => build::<i64>(&device, config, shared, tx, generation),
        SampleFormat::U8 => build::<u8>(&device, config, shared, tx, generation),
        SampleFormat::U16 => build::<u16>(&device, config, shared, tx, generation),
        SampleFormat::U24 => build::<cpal::U24>(&device, config, shared, tx, generation),
        SampleFormat::U32 => build::<u32>(&device, config, shared, tx, generation),
        SampleFormat::U64 => build::<u64>(&device, config, shared, tx, generation),
        SampleFormat::F32 => build::<f32>(&device, config, shared, tx, generation),
        SampleFormat::F64 => build::<f64>(&device, config, shared, tx, generation),
        _ => return Err(OutputError::UnsupportedConfig),
    }?;

    stream.play()?;
    Ok((
        stream,
        Format {
            rate: config.sample_rate(),
            channels: config.channels(),
        },
    ))
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::SupportedStreamConfig,
    shared: &Arc<Shared>,
    tx: &Sender<Command>,
    generation: u64,
) -> Result<cpal::Stream, cpal::Error> {
    let playback = shared.clone();
    let idle_tx = tx.clone();
    let err_tx = tx.clone();
    let channels = usize::from(config.channels());
    let rate = config.sample_rate();
    let mut converter = Converter::new(rate);
    let mut idle = IdleFrames::new(rate);
    device.build_output_stream(
        config.into(),
        move |dst: &mut [T], info| {
            let Ok(mut players) = playback.players.try_lock() else {
                dst.fill(T::EQUILIBRIUM);
                return;
            };
            let ts = info.timestamp();
            let latency = ts.playback.duration_since(ts.callback);
            let mut held = (latency.as_secs_f64() * f64::from(OUTPUT_RATE)).round() as u64
                + converter.queued_frames();
            let mut busy = players.iter().any(crate::Player::playing);
            converter.fill(dst, channels, |buf| {
                held = held.saturating_add(buf.len() as u64);
                busy |= mix_with_latency(buf, players.iter_mut(), 1., held);
            });
            if idle.observe(busy, dst.len() / channels) {
                let _ = idle_tx.send(Command::Idle(generation));
            }
        },
        move |err| {
            let _ = err_tx.send(Command::Error(generation, err));
        },
        None,
    )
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
