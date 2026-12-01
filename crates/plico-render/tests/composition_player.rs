//! MyGO plugins/render/render_test.go TestPlayer and TestPlayerSeeksToFrameStarts,
//! exercised through the actual decoder worker and wgpu pixel readback.
use plico::{Bitmap, Color, UiContext};
use plico_render::{Composition, Frame, MotionBlur, layer, new_player, still};
use plico_video::FramePlayer;
use std::{
    cell::Cell,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    time::Duration,
};

fn seek(player: &mut FramePlayer<Bitmap>, wake: &Receiver<()>, time: Duration) {
    player.seek(time);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while player.waiting_for_frame() {
        wake.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .expect("decoder wake for requested seek");
        player.advance(Duration::ZERO, true, false);
    }
    assert!(player.error().is_none(), "{:?}", player.error());
}

fn scene(cx: &mut UiContext<'_>, f: Frame) {
    // Drawing depends on the retained predecessor state, so a cold random-access
    // render cannot accidentally pass by painting the requested index alone.
    let visited = cx.state(|| Cell::new((-1_i64, 0_u8)));
    let (last, count) = visited.read().get();
    let count = if last == f.index {
        count
    } else {
        assert_eq!(f.index, last + 1);
        visited.read().set((f.index, count + 1));
        count + 1
    };
    layer(cx)
        .background(Color::rgba(count, 0, 255 - count, 255))
        .children(|_| {});
}

#[test]
fn gpu_seek_replays_retained_state_and_selects_the_rounded_frame_boundary() {
    let (tx, rx) = mpsc::channel();
    let mut player = new_player(Composition::new(32, 24, 90, scene).fps(29.97), move || {
        let _ = tx.send(());
    })
    .unwrap();
    player.pause();
    assert_eq!(player.duration(), Some(Duration::from_millis(3003)));
    assert_eq!(&player.image().pixels()[..4], &[1, 0, 254, 255]);
    let at = |i: u64| Duration::from_nanos((i * 1001 * 1_000_000_000 + 15_000) / 30_000);
    for (time, index) in [
        (at(1), 1),
        (at(2) - Duration::from_nanos(1), 1),
        (at(2), 2),
        (at(45), 45),
        (at(88), 88),
        (at(5), 5),
        (Duration::ZERO, 0),
        (Duration::from_secs(3600), 89),
    ] {
        seek(&mut player, &rx, time);
        assert_eq!(
            &player.image().pixels()[..4],
            &[index + 1, 0, 254 - index, 255]
        );
        assert_eq!(player.position(Duration::ZERO), time.min(at(90)));
    }
    assert!(player.ended());
    player.close();
}

#[test]
fn gpu_blurred_preview_matches_export_and_skipped_frames_use_integer_declarations() {
    fn make(
        log: Arc<Mutex<Vec<(i64, f64)>>>,
    ) -> Composition<impl FnMut(&mut UiContext<'_>, Frame) + Send> {
        Composition::new(24, 20, 12, move |cx, frame| {
            log.lock().unwrap().push((frame.index, frame.exact()));
            let red = if frame.exact().fract() > 0.5 { 240 } else { 40 };
            layer(cx)
                .background(Color::rgba(red, 80, 110, 128))
                .children(|_| {});
        })
        .transparent(true)
        .fps(10.)
        .motion_blur(MotionBlur {
            samples: 4,
            shutter_degrees: 180.,
        })
    }
    let log = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = mpsc::channel();
    let mut player = new_player(make(log.clone()), move || {
        let _ = tx.send(());
    })
    .unwrap();
    player.pause();
    log.lock().unwrap().clear();
    seek(&mut player, &rx, Duration::from_millis(950));
    let actual = player.image().clone();
    assert_eq!(actual.dimensions(), [24, 20]);
    assert_eq!(actual.pixels()[3], 128);
    assert_eq!(
        actual.pixels(),
        still(&mut make(Default::default()), 9)
            .unwrap()
            .into_straight_rgba()
    );
    let mut visited = log.lock().unwrap().clone();
    visited.dedup();
    assert_eq!(
        visited
            .iter()
            .filter(|(i, _)| *i < 9)
            .copied()
            .collect::<Vec<_>>(),
        (1..9).map(|i| (i, i as f64)).collect::<Vec<_>>()
    );
    assert_eq!(visited.iter().filter(|(i, _)| *i == 9).count(), 4);
}

#[test]
fn rejects_invalid_and_unrepresentable_compositions_before_playback() {
    assert!(new_player(Composition::new(0, 20, 1, scene), || {}).is_err());
    assert!(new_player(Composition::new(10, 20, u64::MAX, scene), || {}).is_err());
}

#[test]
fn preview_plays_and_loops_on_the_supplied_presentation_clock() {
    let (tx, rx) = mpsc::channel();
    let mut player = new_player(Composition::new(16, 16, 3, scene).fps(10.), move || {
        let _ = tx.send(());
    })
    .unwrap();
    let wait = || rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let ms = Duration::from_millis;
    player.set_loop(true);
    player.advance(ms(0), true, false);
    wait();
    wait();
    player.advance(ms(160), true, false);
    assert_eq!(&player.image().pixels()[..4], &[2, 0, 253, 255]);
    wait();
    player.advance(ms(270), true, false);
    assert_eq!(&player.image().pixels()[..4], &[3, 0, 252, 255]);
    wait();
    assert_eq!(player.advance(ms(320), true, false), Some(ms(400)));
    assert_eq!(player.position(ms(320)), ms(20));
    assert_eq!(&player.image().pixels()[..4], &[1, 0, 254, 255]);
    player.pause();
    player.advance(ms(8_000), true, false);
    assert_eq!(player.position(ms(8_000)), ms(20));
}

#[test]
fn exports_and_rewound_previews_inherit_the_backdrop_and_display_preferences() {
    let prefs = plico::DisplayPreferences {
        reduce_motion: true,
        high_contrast: true,
        reduce_transparency: true,
    };
    let build = || {
        Composition::new(16, 16, 3, move |cx, _| {
            assert_eq!(cx.display_preferences(), prefs);
            assert_eq!(cx.theme().surface, 0x31579a);
        })
        .background(Color::Literal(0x31579a))
        .preferences(prefs)
        .fps(10.)
    };
    let expected = [49, 87, 154, 255];
    assert_eq!(&still(&mut build(), 1).unwrap().rgba()[..4], &expected);
    let (tx, rx) = mpsc::channel();
    let mut player = new_player(build(), move || {
        let _ = tx.send(());
    })
    .unwrap();
    assert_eq!(&player.image().pixels()[..4], &expected);
    player.pause();
    seek(&mut player, &rx, Duration::from_millis(200));
    seek(&mut player, &rx, Duration::ZERO);
    assert_eq!(&player.image().pixels()[..4], &expected);
    let mut transparent = Composition::new(16, 16, 1, |_, _| {})
        .background(Color::Literal(0x31579a))
        .transparent(true);
    assert_eq!(&still(&mut transparent, 0).unwrap().rgba()[..4], &[0; 4]);
}

#[test]
fn zero_scale_uses_one_physical_pixel_per_dip() {
    let build = |scale| {
        Composition::new(90, 60, 1, |cx, _| {
            plico::prelude::column(cx)
                .width(20.)
                .height(10.)
                .background(Color::Literal(0xff0000))
                .end();
        })
        .scale(scale)
    };
    for (scale, edge) in [(0., 20), (1., 20), (1.5, 30)] {
        let frame = still(&mut build(scale), 0).unwrap();
        assert_eq!((frame.width(), frame.height()), (90, 60));
        let pixels = frame.rgba().as_chunks::<4>().0;
        assert_eq!(pixels[edge - 1], [255, 0, 0, 255]);
        assert_ne!(pixels[edge], [255, 0, 0, 255]);
    }
}

#[test]
fn exports_and_previews_reject_durations_outside_the_virtual_clock_before_drawing() {
    let build =
        || Composition::new(16, 16, 200_000_000, |_, _| panic!("invalid timeline drew")).fps(0.01);
    assert!(matches!(
        still(&mut build(), 0),
        Err(plico_render::Error::InvalidComposition { .. })
    ));
    assert!(new_player(build(), || {}).is_err());
}

#[test]
fn export_and_preview_share_the_catalog_across_nested_views_and_seeks() {
    let catalog = Arc::new(plico_i18n::Catalog::new("ja", ["record-label = 録画"]).unwrap());
    let build = || {
        Composition::new(16, 16, 3, |cx, _| {
            layer(cx).children(|cx| {
                assert_eq!(cx.localizer().locale(), "ja");
                let color = if cx.tr("record-label", "Record") == "録画" {
                    Color::Literal(0x214678)
                } else {
                    Color::Literal(0xffffff)
                };
                layer(cx).background(color).end();
            });
        })
        .localized(catalog.clone())
        .fps(10.)
    };
    let expected = [33, 70, 120, 255];
    assert_eq!(&still(&mut build(), 2).unwrap().rgba()[..4], &expected);
    let (tx, rx) = mpsc::channel();
    let mut player = new_player(build(), move || {
        let _ = tx.send(());
    })
    .unwrap();
    player.pause();
    seek(&mut player, &rx, Duration::from_millis(200));
    seek(&mut player, &rx, Duration::ZERO);
    assert_eq!(&player.image().pixels()[..4], &expected);
}
