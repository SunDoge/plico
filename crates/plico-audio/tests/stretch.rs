use plico_audio::{Decoder, OUTPUT_RATE, Player, Result, Sound, Stream, mix};
use std::{
    f64::consts::TAU,
    sync::{Arc, mpsc},
    time::Duration,
};

fn tone(rate: u32, frames: usize, frequencies: &[f64]) -> Vec<f32> {
    (0..frames)
        .flat_map(|i| {
            frequencies
                .iter()
                .map(move |f| (0.5 * (TAU * f * i as f64 / f64::from(rate)).sin()) as f32)
        })
        .collect()
}

fn sound(rate: u32, seconds: f64, frequencies: &[f64]) -> Arc<Sound> {
    Arc::new(
        Sound::new(
            rate,
            frequencies.len() as u16,
            tone(
                rate,
                (seconds * f64::from(rate)).round() as usize,
                frequencies,
            ),
        )
        .unwrap(),
    )
}

fn render(player: &mut Player, count: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.; 2]; count];
    for chunk in out.chunks_mut(257) {
        mix(chunk, [&mut *player], 1.);
    }
    out
}

fn frequency(output: &[[f32; 2]], channel: usize) -> f64 {
    // Interpolate the first and last rising zero crossings at sub-frame precision.
    let mut crossings = output.windows(2).enumerate().filter_map(|(i, pair)| {
        let a = f64::from(pair[0][channel]);
        let b = f64::from(pair[1][channel]);
        if a <= 0. && b > 0. {
            Some(i as f64 - a / (b - a))
        } else {
            None
        }
    });
    let first = crossings.next().unwrap();
    let (cycles, last) = crossings.fold((0, first), |(cycles, _), last| (cycles + 1, last));
    f64::from(OUTPUT_RATE) * f64::from(cycles) / (last - first)
}

#[test]
fn preserved_and_default_pitch_at_native_and_different_source_rates() {
    for (rate, freqs) in [(48_000, &[220.][..]), (44_100, &[220., 330.][..])] {
        let sound = sound(rate, 2., freqs);
        for preserve in [false, true] {
            let mut p = Player::from_sound(sound.clone());
            assert!(!p.preserves_pitch());
            p.set_speed(1.5);
            p.set_preserves_pitch(preserve).unwrap();
            p.play();
            let block = render(&mut p, 48_000);
            for (ch, f) in freqs.iter().enumerate() {
                let got = frequency(&block[12_000..36_000], ch);
                let want = f * if preserve { 1. } else { 1.5 };
                assert!(
                    (got - want).abs() < 1.,
                    "rate={rate} preserve={preserve} ch={ch} measured {got} Hz, expected {want}"
                );
            }
        }
    }
}

#[test]
fn stretched_duration_and_position_follow_source_time() {
    for speed in [0.5, 1., 1.5, 2., 4.] {
        let mut p = Player::from_sound(sound(48_000, 1., &[220.]));
        p.set_speed(speed);
        p.set_preserves_pitch(true).unwrap();
        p.play();
        render(&mut p, 4800);
        assert!(
            (p.mixed_position().as_secs_f64() - 0.1 * speed).abs() < 0.00003,
            "speed {speed}"
        );
        let mut frames = 4800;
        let mut block = [[0.; 2]; 64];
        while p.playing() && frames < 150_000 {
            mix(&mut block, [&mut p], 1.);
            frames += block.len();
        }
        assert!(!p.playing());
        assert!(
            (frames as f64 / 48000. - 1. / speed).abs() < 0.035,
            "speed {speed}, rendered {frames}"
        );
        assert_eq!(p.mixed_position(), Duration::from_secs(1));
    }
}

#[test]
fn switching_while_looping_keeps_phase_and_seek_resets_overlap() {
    let snd = sound(48_000, 0.5, &[200.]);
    let mut p = Player::from_sound(snd.clone());
    p.play();
    p.set_loop(true);
    let mut out = render(&mut p, 221);
    for (preserve, speed) in [
        (true, 1.5),
        (true, 0.5),
        (false, 1.5),
        (true, 3.),
        (false, 1.),
    ] {
        p.set_speed(speed);
        p.set_preserves_pitch(preserve).unwrap();
        out.extend(render(&mut p, 12_000));
    }
    for sample in out.windows(2) {
        let delta = (sample[1][0] - sample[0][0]).abs();
        assert!(delta < 0.06, "phase discontinuity {delta}");
    }
    assert!(
        out.as_chunks::<480>()
            .0
            .iter()
            .all(|chunk| chunk.iter().any(|s| s[0].abs() > 0.4))
    );
    p.set_preserves_pitch(true).unwrap();
    p.seek(Duration::from_millis(250));
    assert_eq!(p.mixed_position(), Duration::from_millis(250));
    let after = render(&mut p, 2000);
    for (frame, expected) in after.iter().zip(&snd.samples()[12_000..]) {
        assert!((frame[0] - expected).abs() < 0.0001);
    }
}

struct Gate {
    requests: mpsc::Sender<mpsc::Sender<Vec<f32>>>,
}
impl Decoder for Gate {
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        OUTPUT_RATE
    }
    fn frame_count(&self) -> Option<u64> {
        None
    }
    fn seek_frame(&mut self, _frame: u64) -> Result<()> {
        Ok(())
    }
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let (tx, rx) = mpsc::channel();
        if self.requests.send(tx).is_err() {
            return Ok(0);
        }
        let frames = rx.recv().unwrap_or_default();
        dst[..frames.len()].copy_from_slice(&frames);
        Ok(frames.len())
    }
}

#[test]
fn late_stream_holds_position_and_resumes_its_partial_analysis_window() {
    let (tx, rx) = mpsc::channel();
    let mut p = Player::from_stream(Stream::new(Gate { requests: tx }).unwrap());
    p.set_speed(2.);
    p.set_preserves_pitch(true).unwrap();
    p.play();
    let deadline = Duration::from_secs(2);
    let samples = tone(48_000, 8192, &[330.]);
    let mut pending = rx.recv_timeout(deadline).unwrap();
    pending.send(samples[..1200].to_vec()).unwrap();
    pending = rx.recv_timeout(deadline).unwrap();
    assert!(render(&mut p, 2000).iter().all(|s| *s == [0.; 2]));
    assert_eq!(p.mixed_position(), Duration::ZERO);
    for chunk in samples[1200..].chunks(2048) {
        pending.send(chunk.to_vec()).unwrap();
        pending = rx.recv_timeout(deadline).unwrap();
    }
    let audio = render(&mut p, 3000);
    assert!((frequency(&audio[200..], 0) - 330.).abs() < 1.);
    assert_eq!(p.mixed_position(), Duration::from_millis(125));
    drop(p);
    pending.send(vec![]).unwrap();
}
