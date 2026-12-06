use super::{Easing, MotionArena};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[test]
#[ignore = "release benchmark"]
fn profile_bulk_style_retarget() {
    const SAMPLES: usize = 200;
    let duration = Duration::from_millis(200);
    let frame = Duration::from_millis(8);

    for tracks in [128, 2048, 8192] {
        let mut arena = MotionArena::<43>::default();
        let ids: Vec<_> = (0..tracks)
            .map(|_| arena.insert_tween([0.; 43], [0.; 43], duration, Easing::EaseInOut))
            .collect();
        let mut dirty = Vec::new();
        let mut retarget = Vec::with_capacity(SAMPLES);
        let mut sample = Vec::with_capacity(SAMPLES);
        for frame_number in 0..SAMPLES + 20 {
            let target = [if frame_number % 2 == 0 { 1. } else { -1. }; 43];
            let start = Instant::now();
            for &id in &ids {
                black_box(arena.retarget_tween(id, target, duration, Easing::EaseInOut));
            }
            let retarget_elapsed = start.elapsed();
            let start = Instant::now();
            arena.advance_into(frame, &mut dirty);
            let sample_elapsed = start.elapsed();
            assert_eq!(dirty, ids);
            black_box(&dirty);
            if frame_number >= 20 {
                retarget.push(retarget_elapsed);
                sample.push(sample_elapsed);
            }
        }
        retarget.sort_unstable();
        sample.sort_unstable();
        eprintln!(
            "{tracks} tracks: retarget p50 {:?} p95 {:?}, sample p50 {:?} p95 {:?}",
            retarget[SAMPLES / 2],
            retarget[SAMPLES * 95 / 100],
            sample[SAMPLES / 2],
            sample[SAMPLES * 95 / 100],
        );
    }
}
