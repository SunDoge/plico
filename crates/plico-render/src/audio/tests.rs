use super::*;
use std::f64::consts::TAU;

fn play(sound: &Arc<Sound>, origin: i64, start: Duration, volume: f64, looping: bool) -> Play {
    Play {
        voice: Voice {
            sound: sound.clone(),
            origin,
            start,
        },
        volume,
        looping,
    }
}

#[test]
fn fractional_frame_rate_correctly_resamples_without_frame_boundary_jumps() {
    let sound = Arc::new(
        Sound::new(
            44100,
            1,
            (0..44100)
                .map(|i| (0.5 * (TAU * 1000. * f64::from(i) / 44100.).sin()) as f32)
                .collect(),
        )
        .unwrap(),
    );
    let mut mixer = Mixer::new(30000, 1001);
    let start = 3. * 1001. / 30000.;
    for i in 3..24 {
        let first = mixer.sample_at(i);
        for (k, s) in mixer
            .frame(i, &[play(&sound, 3, Duration::ZERO, 1., false)])
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
        {
            let t = (first as usize + k) as f64 / 48000. - start;
            if t < 0.001 {
                continue;
            }
            let expected = (0.5 * (TAU * 1000. * t).sin()) as f32;
            assert!(
                (s[0] - expected).abs() < 0.0018,
                "frame {i}, offset {k}, {s:?} {expected}"
            );
            assert_eq!(s[0], s[1]);
        }
    }
}

#[test]
fn trims_loops_deduplicates_and_ramps_each_voice_independently() {
    let sound = Arc::new(Sound::new(48000, 2, vec![0.9, 0.9, 0.6, -0.6, 0.3, -0.3]).unwrap());
    let start = Duration::from_secs_f64(1. / 48000.);
    let note = |volume| play(&sound, 0, start, volume, true);
    let mut mixer = Mixer::new(12000, 1);
    let first = mixer.frame(0, &[note(0.5), note(0.5)]);
    for (a, b) in first
        .iter()
        .zip([0.3, -0.3, 0.15, -0.15, 0.3, -0.3, 0.15, -0.15])
    {
        assert!((a - b).abs() < 0.001, "{first:?}");
    }
    let ramp = mixer.frame(1, &[note(1.)]);
    for (a, b) in ramp
        .iter()
        .zip([0.375, -0.375, 0.225, -0.225, 0.525, -0.525, 0.3, -0.3])
    {
        assert!((a - b).abs() < 0.001, "{ramp:?}");
    }
    let no_loop = mixer.frame(2, &[play(&sound, 0, start, 1., false)]);
    assert_eq!(no_loop, [0.; 8]);
}

#[test]
fn mixed_voices_clip_and_absent_frames_reset_previous_gain() {
    let a = Arc::new(Sound::new(48000, 1, vec![0.8; 32]).unwrap());
    let b = Arc::new(Sound::new(48000, 1, vec![0.9; 32]).unwrap());
    let mut mixer = Mixer::new(12000, 1);
    assert_eq!(
        mixer.frame(
            0,
            &[
                play(&a, 0, Duration::ZERO, 1., false),
                play(&b, 0, Duration::ZERO, 1., false)
            ]
        ),
        [1.; 8]
    );
    assert_eq!(mixer.frame(1, &[]), [0.; 8]);
    assert_eq!(
        mixer.frame(2, &[play(&a, 0, Duration::ZERO, 0.5, false)]),
        [0.4; 8]
    );
}
