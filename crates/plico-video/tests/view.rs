use plico::{Bitmap, DisplayPreferences, Engine, FrameTime};
use plico_video::{FramePlayer, VideoFrame, video};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn show(engine: &mut Engine, player: &mut FramePlayer<Bitmap>, now: u64, mounted: bool) {
    engine.set_time(FrameTime {
        now: ms(now),
        ..Default::default()
    });
    engine
        .frame_declarations(|cx| {
            if mounted {
                video(cx, player).aria_label("Sample");
            }
        })
        .unwrap();
}

#[test]
fn video_wakes_only_for_visible_motion_and_resumes_after_being_remounted() {
    let mut engine = Engine::default();
    let mut player = FramePlayer::from_frames(
        (0..3)
            .map(|v| VideoFrame {
                image: Bitmap::from_rgba(1, 1, vec![v, 0, 0, 255]).unwrap(),
                duration: ms(100),
            })
            .collect(),
    )
    .unwrap();
    let first = player.image().clone();
    show(&mut engine, &mut player, 0, true);
    assert_eq!(engine.wake_deadline(), Some(ms(100)));
    show(&mut engine, &mut player, 125, true);
    let second = player.image().clone();
    assert_ne!(second, first);
    engine.set_window_occluded(true);
    show(&mut engine, &mut player, 125, true);
    assert_eq!(engine.wake_deadline(), None);
    engine.set_window_occluded(false);
    show(&mut engine, &mut player, 2000, true);
    assert_eq!(engine.wake_deadline(), Some(ms(2075)));
    show(&mut engine, &mut player, 2000, false);
    show(&mut engine, &mut player, 4000, true);
    assert_eq!(engine.wake_deadline(), Some(ms(4075)));
    engine.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    show(&mut engine, &mut player, 4000, true);
    assert_eq!(player.image(), &first);
    assert_eq!(engine.wake_deadline(), None);
    engine.set_display_preferences(Default::default());
    show(&mut engine, &mut player, 5000, true);
    assert_eq!(player.image(), &second);
    assert_eq!(engine.wake_deadline(), Some(ms(5075)));
}
