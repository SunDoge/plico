//! MyGO audio/position_test.go: a simulated output queue measured in mixer frames.
use plico_audio::{Decoder, OUTPUT_RATE, Player, Result, Sound, Stream, mix_with_latency};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

fn time(frame: u64) -> Duration {
    Duration::from_secs_f64(frame as f64 / f64::from(OUTPUT_RATE))
}
fn at(p: &Player, frame: u64) {
    assert_eq!(p.position(), time(frame));
}
fn render(p: &mut Player, frames: usize, held: u64) {
    mix_with_latency(&mut vec![[0.; 2]; frames], [p], 1., held);
}
fn clip(frames: usize) -> Player {
    Player::from_sound(Arc::new(
        Sound::new(OUTPUT_RATE, 1, vec![0.3; frames]).unwrap(),
    ))
}

#[test]
fn position_tracks_the_device_queue_and_reopen_drops_old_latency() {
    let mut p = clip(48_000);
    p.play();
    render(&mut p, 2400, 4800);
    at(&p, 0);
    render(&mut p, 2400, 4800);
    at(&p, 0);
    render(&mut p, 3000, 4800);
    at(&p, 3000);
    assert_eq!(p.mixed_position(), time(7800));
    p.discard_output_latency();
    at(&p, 7800);
    render(&mut p, 200, 4800);
    at(&p, 7800);
}

#[test]
fn pause_drains_fade_seek_applies_immediately_and_resume_waits_for_queue() {
    let mut p = clip(240_000);
    p.play();
    render(&mut p, 10000, 4800);
    p.pause();
    at(&p, 5200);
    render(&mut p, 2000, 4800);
    at(&p, 7200);
    render(&mut p, 9600, 4800);
    at(&p, 10240);
    p.play();
    render(&mut p, 4700, 4800);
    at(&p, 10240);
    render(&mut p, 600, 4800);
    at(&p, 10740);
    p.seek(time(96_000));
    at(&p, 96_000);
    render(&mut p, 4700, 4800);
    at(&p, 96_000);
    render(&mut p, 600, 4800);
    at(&p, 96_500);
    p.stop();
    at(&p, 0);
}

#[test]
fn device_hears_speed_and_loop_changes_at_their_output_frame() {
    let mut p = clip(480_000);
    p.set_speed(2.);
    p.play();
    render(&mut p, 14400, 4800);
    at(&p, 19200);
    p.set_speed(0.5);
    render(&mut p, 7200, 4800);
    at(&p, 30000);
    let mut p = clip(100);
    p.set_loop_range(time(30), Some(time(60)));
    p.play();
    render(&mut p, 160, 50);
    at(&p, 50);
    render(&mut p, 10, 50);
    at(&p, 30);
}

struct Gate(mpsc::Sender<mpsc::Sender<usize>>);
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
    fn seek_frame(&mut self, _: u64) -> Result<()> {
        Ok(())
    }
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let (tx, rx) = mpsc::channel();
        if self.0.send(tx).is_err() {
            return Ok(0);
        }
        let n = rx.recv().unwrap_or(0);
        dst[..n].fill(0.1);
        Ok(n)
    }
}
#[test]
fn source_underrun_in_the_middle_of_a_block_is_heard_as_a_plateau() {
    let (tx, rx) = mpsc::channel();
    let mut p = Player::from_stream(Stream::new(Gate(tx)).unwrap());
    let receive = || rx.recv_timeout(Duration::from_secs(2)).unwrap();
    receive().send(1000).unwrap();
    let next = receive();
    p.play();
    render(&mut p, 6800, 4800);
    at(&p, 998);
    next.send(2048).unwrap();
    let pending = receive();
    render(&mut p, 500, 4800);
    at(&p, 998);
    render(&mut p, 4800, 4800);
    at(&p, 1498);
    drop(p);
    pending.send(0).unwrap();
}

#[test]
fn natural_end_replays_once_and_cancel_pause_stop_and_loops_emit_nothing() {
    let mut p = clip(100);
    let (tx, rx) = mpsc::channel();
    let mut subscription = p
        .on_end(move || tx.send(std::thread::current().id()).unwrap())
        .unwrap();
    let (tx2, rx2) = mpsc::channel();
    let _second = p.on_end(move || tx2.send(()).unwrap()).unwrap();
    for _ in 0..2 {
        p.play();
        render(&mut p, 151, 32);
        assert_ne!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            std::thread::current().id()
        );
        rx2.recv_timeout(Duration::from_secs(2)).unwrap();
        render(&mut p, 500, 32);
        at(&p, 100);
    }
    p.play();
    render(&mut p, 50, 32);
    p.pause();
    render(&mut p, 200, 32);
    p.seek(time(0));
    p.set_loop(true);
    p.play();
    render(&mut p, 500, 32);
    p.stop();
    render(&mut p, 500, 32);
    p.set_loop(false);
    subscription.cancel();
    subscription.cancel();
    p.seek(time(0));
    p.play();
    render(&mut p, 200, 32);
    rx2.recv_timeout(Duration::from_secs(2)).unwrap();
    drop(p);
    drop(_second);
    // Drain after worker shutdown, making negative assertions independent of scheduling.
    assert_eq!(rx.into_iter().count(), 0);
    assert_eq!(rx2.into_iter().count(), 0);
}

#[test]
fn heard_position_interpolates_original_source_frames_during_pitch_preservation() {
    let mut p = clip(3 * 48_000);
    p.set_speed(1.5);
    p.set_preserves_pitch(true).unwrap();
    p.play();
    render(&mut p, 14_400, 4_800);
    at(&p, 14_400);
    p.set_speed(2.);
    render(&mut p, 4_800, 4_800);
    at(&p, 21_600);
    p.seek(time(48_000));
    at(&p, 48_000);
    render(&mut p, 5_800, 4_800);
    at(&p, 50_000);
}

#[test]
fn a_stream_of_unknown_duration_finishes_at_its_last_frame() {
    let (tx, rx) = mpsc::channel();
    let mut p = Player::from_stream(Stream::new(Gate(tx)).unwrap());
    let recv = || rx.recv_timeout(Duration::from_secs(2)).unwrap();
    recv().send(1000).unwrap();
    let eof = recv();
    p.play();
    render(&mut p, 1100, 0);
    assert!(p.playing());
    at(&p, 998);
    eof.send(0).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while p.playing() {
        render(&mut p, 128, 0);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    at(&p, 1000);
}
