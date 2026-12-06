use plico_audio::{OUTPUT_RATE, Player, Sound, mix};
use std::{sync::Arc, time::Duration};

fn sound(channels: u16, samples: Vec<f32>) -> Player {
    Player::from_sound(Arc::new(
        Sound::new(OUTPUT_RATE, channels, samples).unwrap(),
    ))
}
fn time(frame: u32) -> Duration {
    Duration::from_secs_f64(f64::from(frame) / f64::from(OUTPUT_RATE))
}
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn intro_once_then_gapless_repeats_and_read_through_after_loop_disabled() {
    let mut p = sound(1, (0..100).map(|i| i as f32 / 200.).collect());
    p.set_loop_range(time(30), Some(time(60)));
    p.play();
    let mut out = [[0.; 2]; 200];
    assert!(mix(&mut out, [&mut p], 1.));
    for (i, pair) in out.iter().enumerate() {
        let at = if i < 60 { i } else { 30 + (i - 60) % 30 };
        near(pair[0], at as f32 / 200.);
        near(pair[1], pair[0]);
    }
    assert_eq!(p.mixed_position(), time(50));
    p.set_loop(false);
    let mut tail = [[0.; 2]; 1000];
    assert!(!mix(&mut tail, [&mut p], 1.));
    let last = tail.iter().rposition(|v| v[0] != 0.).unwrap();
    near(tail[last][0], 99. / 200.);
    near(tail[last - 39][0], 60. / 200.);
    assert!(!p.playing());
    p.play();
    mix(&mut out[..2], [&mut p], 1.);
    near(out[1][0], 1. / 200.);
}

#[test]
fn mixing_and_panning_accumulate_before_clipping() {
    let mut a = sound(2, vec![0.25, 0.5, 0.25, 0.5]);
    let mut b = sound(1, vec![0.5, 0.5]);
    a.set_pan(-1.);
    b.set_pan(1.);
    b.set_volume(2.);
    a.play();
    b.play();
    let mut out = [[0.99; 2]; 2];
    mix(&mut out, [&mut a, &mut b], 1.);
    for pair in out {
        near(pair[0], 0.75);
        near(pair[1], 1.);
    }
    assert!(!mix(&mut out, [&mut a, &mut b], 1.));
    assert_eq!(out, [[0.; 2]; 2]);
}

#[test]
fn pause_and_resume_ramp_for_five_milliseconds_across_output_blocks() {
    let mut p = sound(1, vec![0.5; 2000]);
    p.play();
    let mut out = [[0.; 2]; 240];
    mix(&mut out[..1], [&mut p], 1.);
    near(out[0][0], 0.5);
    p.pause();
    mix(&mut out[..80], [&mut p], 1.);
    mix(&mut out[80..], [&mut p], 1.);
    near(out[0][0], 0.5 * 239. / 240.);
    near(out[239][0], 0.);
    assert!(!mix(&mut out[..1], [&mut p], 1.));
    p.play();
    mix(&mut out, [&mut p], 1.);
    near(out[0][0], 0.5 / 240.);
    near(out[239][0], 0.5);
}

#[test]
fn interpolation_speed_seek_and_block_size_are_independent() {
    let samples = (0..1000)
        .map(|i| (i as f32 * 0.05).sin() * 0.5)
        .collect::<Vec<_>>();
    for step in [0.5, 1., 1.4, 2., 6.] {
        let setup = || {
            let mut p = sound(1, samples.clone());
            p.seek(time(100));
            p.set_speed(step);
            p.play();
            p
        };
        let mut one = setup();
        let mut split = setup();
        let mut a = [[0.; 2]; 140];
        let mut b = a;
        mix(&mut a, [&mut one], 1.);
        for part in b.chunks_mut(13) {
            mix(part, [&mut split], 1.);
        }
        assert_eq!(a, b);
        let want = time(100 + (140. * step).round() as u32);
        assert!(one.mixed_position().abs_diff(want) < Duration::from_micros(1));
        assert!(a.iter().any(|s| s[0].abs() > 0.01));
    }
}

#[test]
fn returning_to_original_speed_keeps_the_fractional_cursor() {
    let mut player = sound(1, (0..2048).map(|i| i as f32 / 2048.).collect());
    player.play();
    assert!(mix(&mut [[0.; 2]; 256], [&mut player], 1.));
    player.set_speed(0.5);
    let mut out = [[0.; 2]; 4];
    assert!(mix(&mut out[..1], [&mut player], 1.));
    near(out[0][0], 256. / 2048.);

    player.set_speed(1.);
    assert!(mix(&mut out, [&mut player], 1.));
    for (i, pair) in out.iter().enumerate() {
        let expected = (256.5 + i as f32) / 2048.;
        near(pair[0], expected);
        near(pair[1], expected);
    }
    player.seek(time(512));
    // Seeking ramps the gain for 240 frames independently of resampling.
    assert!(mix(&mut [[0.; 2]; 240], [&mut player], 1.));
    assert!(mix(&mut out, [&mut player], 1.));
    for (i, pair) in out.iter().enumerate() {
        assert_eq!(*pair, [(752 + i) as f32 / 2048.; 2]);
    }
}

#[test]
#[ignore = "manual Release benchmark for the realtime mixer"]
fn profile_mixer_resampling() {
    use std::{hint::black_box, time::Instant};

    for (channels, speed) in [(1, 1.), (1, 2.), (1, 3.2), (2, 1.), (2, 2.), (2, 3.2)] {
        let mut players: Vec<_> = (0..4)
            .map(|voice| {
                let samples = (0..4096)
                    .flat_map(|frame| {
                        let x = frame as f32 * (0.019 + voice as f32 * 0.007);
                        [x.sin() * 0.14, x.cos() * 0.11]
                            .into_iter()
                            .take(usize::from(channels))
                    })
                    .collect();
                let mut player = sound(channels, samples);
                player.set_speed(speed);
                player.set_loop(true);
                player.play();
                player
            })
            .collect();
        let mut output = [[0.; 2]; 512];
        let mut samples = Vec::new();
        let mut digest = 0xcbf29ce484222325_u64;
        for i in 0..160 {
            let started = Instant::now();
            assert!(mix(black_box(&mut output), &mut players, 1.));
            if i >= 16 {
                samples.push(started.elapsed());
            }
            for pair in output {
                for value in pair {
                    digest = (digest ^ u64::from(value.to_bits())).wrapping_mul(0x100000001b3);
                }
            }
        }
        samples.sort_unstable();
        eprintln!(
            "channels={channels} speed={speed} four voices p50={:.3?} digest={digest:016x}",
            samples[samples.len() / 2],
        );
    }
}

#[test]
fn a_stream_underrun_preserves_its_playhead_and_resumes_in_stereo() {
    use plico_audio::{Decoder, Result, Stream};
    use std::{sync::mpsc, time::Instant};
    struct Source(Option<mpsc::Receiver<()>>);
    impl Decoder for Source {
        fn channels(&self) -> u16 {
            2
        }
        fn sample_rate(&self) -> u32 {
            OUTPUT_RATE
        }
        fn frame_count(&self) -> Option<u64> {
            Some(2)
        }
        fn seek_frame(&mut self, _: u64) -> Result<()> {
            Ok(())
        }
        fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
            let Some(gate) = self.0.take() else {
                return Ok(0);
            };
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
            dst[..4].copy_from_slice(&[0.125, -0.25, 0.375, -0.5]);
            Ok(4)
        }
    }
    let (tx, rx) = mpsc::channel();
    let mut p = Player::from_stream(Stream::new(Source(Some(rx))).unwrap());
    p.play();
    let mut pair = [[1.; 2]; 1];
    assert!(mix(&mut pair, [&mut p], 1.));
    assert_eq!(pair, [[0.; 2]]);
    assert_eq!(p.mixed_position(), Duration::ZERO);
    tx.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut heard = Vec::new();
    while p.playing() {
        mix(&mut pair, [&mut p], 1.);
        if pair[0] != [0.; 2] {
            heard.push(pair[0]);
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(heard, [[0.125, -0.25], [0.375, -0.5]]);
    assert_eq!(p.mixed_position(), time(2));
}
