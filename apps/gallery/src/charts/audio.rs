//! Sample data shared by the audio waveform previews.
use plico_audio::{Peak, Sound, read_peaks};
use std::{f32::consts::TAU, sync::OnceLock};

const RATE: u32 = 8000;
pub(crate) const FRAMES: u32 = RATE * 2;
pub(crate) const GROUPS: [usize; 3] = [64, 256, 1024];

pub(crate) fn peaks(index: usize) -> &'static [Peak] {
    static SOUND: OnceLock<Sound> = OnceLock::new();
    static PEAKS: [OnceLock<Vec<Peak>>; 3] = [const { OnceLock::new() }; 3];
    let sound = SOUND.get_or_init(|| {
        let mut samples = Vec::with_capacity(FRAMES as usize * 2);
        for i in 0..FRAMES {
            let t = i as f32 / RATE as f32;
            let beat = (t * 4.).fract();
            let envelope = (beat * 24.).min(1.) * (-beat * 4.).exp();
            for hz in [220., 330.] {
                samples.push(envelope * (TAU * hz * t).sin());
            }
        }
        Sound::new(RATE, 2, samples).expect("valid stereo signal")
    });
    PEAKS[index].get_or_init(|| {
        read_peaks(&mut sound.decoder(), GROUPS[index])
            .expect("valid peak group")
            .0
    })
}
