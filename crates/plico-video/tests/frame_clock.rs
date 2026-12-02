use plico_video::{FramePlayer, FramePlayerError, VideoFrame};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
fn clip() -> FramePlayer<u8> {
    FramePlayer::from_frames(
        [0, 40, 60]
            .into_iter()
            .enumerate()
            .map(|(i, n)| VideoFrame {
                image: i as u8,
                duration: ms(n),
            })
            .collect(),
    )
    .unwrap()
}

#[test]
fn immediate_first_frame_zero_duration_and_clocked_boundaries() {
    assert!(matches!(
        FramePlayer::<u8>::from_frames(vec![]),
        Err(FramePlayerError::Empty)
    ));
    let mut p = clip();
    assert_eq!(p.duration(), Some(ms(200)));
    assert_eq!(*p.image(), 0);
    assert_eq!(p.advance(ms(300), true, false), Some(ms(400)));
    assert_eq!(p.position(ms(399)), ms(99));
    assert_eq!(p.advance(ms(400), true, false), Some(ms(440)));
    assert_eq!(*p.image(), 1);
    assert_eq!(p.advance(ms(440), true, false), Some(ms(500)));
    assert_eq!(*p.image(), 2);
    assert_eq!(p.advance(ms(500), true, false), None);
    assert!(p.ended());
    assert_eq!(p.position(ms(600)), ms(200));
    p.play();
    assert_eq!(*p.image(), 0);
    assert_eq!(p.position(ms(600)), ms(0));
}

#[test]
fn pause_hold_seek_past_end_and_rate() {
    let mut p = clip();
    p.advance(ms(0), true, false);
    p.advance(ms(30), true, false);
    p.pause();
    p.advance(ms(450), true, false);
    assert_eq!(p.position(ms(450)), ms(30));
    p.seek(ms(123));
    assert_eq!(*p.image(), 1);
    assert!(!p.waiting_for_frame());
    assert!(!p.playing());
    p.play();
    p.set_rate(2.);
    assert_eq!(
        p.advance(ms(500), true, false),
        Some(ms(500) + Duration::from_micros(8_500))
    );
    p.seek(Duration::MAX);
    assert_eq!(*p.image(), 2);
    assert!(p.ended());
    p.seek(ms(0));
    assert!(p.playing());
    p.set_rate(f64::NAN);
    assert_eq!(p.rate(), 1.);
}

#[test]
fn loop_skips_late_frames_and_stalls_do_not_consume_suspended_time() {
    let mut p = clip();
    p.set_loop(true);
    p.advance(ms(0), true, false);
    p.advance(ms(181), true, false);
    assert_eq!(*p.image(), 2);
    assert_eq!(p.advance(ms(215), true, false), Some(ms(300)));
    assert_eq!(*p.image(), 0);
    assert_eq!(p.position(ms(215)), ms(15));
    assert_eq!(p.advance(ms(9_000), true, false), Some(ms(9_040)));
    assert_eq!(*p.image(), 1);
    assert_eq!(p.position(ms(9_000)), ms(100));
    p.set_rate(f64::MAX);
    p.advance(ms(9_001), true, false);
    assert!(p.position(ms(9_001)) < ms(200));
}

#[test]
fn hidden_or_reduced_motion_hold_time_and_close_is_terminal() {
    let mut p = clip();
    p.advance(ms(0), true, false);
    p.advance(ms(105), true, false);
    assert_eq!(*p.image(), 1);
    assert_eq!(p.advance(ms(105), false, false), None);
    assert_eq!(p.advance(ms(900), true, true), None);
    assert_eq!(*p.image(), 0);
    assert_eq!(p.advance(ms(1_000), true, false), Some(ms(1_035)));
    assert_eq!(*p.image(), 1);
    p.close();
    p.play();
    p.seek(ms(0));
    assert_eq!(p.advance(ms(10_000), true, false), None);
    assert!(!p.playing());
    assert_eq!(*p.image(), 1);
}

#[path = "frame_clock/gif.rs"]
mod gif;

#[path = "frame_clock/apng.rs"]
mod apng;
