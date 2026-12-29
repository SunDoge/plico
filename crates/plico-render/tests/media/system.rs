//! Signal shared by native encoder tests. Peak ranges are measured in samples.
use plico_render::{Codec, Composition, Encoder, Sound, VideoOptions, video};
use plico_tree::{Color, widgets::column};
use std::{ops::Range, path::Path, sync::Arc};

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

/// Native encoder contract: an exact-rate, two-color clip, optional delayed tone,
/// and a deliberately missing executable to catch accidental FFmpeg fallbacks.
#[track_caller]
pub fn export(
    path: &Path,
    codec: Codec,
    constant_rate: bool,
    [width, height]: [u32; 2],
    frames: u64,
    colors: [Color; 2],
    audio: Option<(&Arc<Sound>, i64)>,
) {
    let mut comp = Composition::new(width, height, frames, |ui, f| {
        if let Some((tone, start)) = audio
            && f.index >= start
        {
            f.audio(tone, Default::default());
        }
        let color = if f.index < (frames / 2) as i64 {
            colors[0]
        } else {
            colors[1]
        };
        column().size_full().background(color).show_empty(ui);
    })
    .fps(30000. / 1001.)
    .transparent(codec == Codec::ProRes4444);
    video(
        &mut comp,
        path,
        VideoOptions {
            encoder: Encoder::System,
            codec,
            constant_rate,
            ffmpeg: Some(path.with_file_name("no-ffmpeg")),
            ..Default::default()
        },
    )
    .unwrap();
}
