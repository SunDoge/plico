//! Signal shared by native encoder tests. Peak ranges are measured in samples.
use plico_render::Sound;
use std::{ops::Range, sync::Arc};

pub fn tone() -> Arc<Sound> {
    Arc::new(
        Sound::new(
            48_000,
            1,
            (0..48_000)
                .map(|i| {
                    (0.4 * (f64::from(i) * 440. * std::f64::consts::TAU / 48000.).sin()) as f32
                })
                .collect(),
        )
        .unwrap(),
    )
}

pub fn peak(pcm: &[u8], range: Range<usize>) -> f32 {
    pcm.as_chunks::<4>().0[range]
        .iter()
        .map(|v| f32::from_le_bytes(*v).abs())
        .fold(0., f32::max)
}
