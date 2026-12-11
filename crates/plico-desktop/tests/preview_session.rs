#![cfg(feature = "wgpu")]
use plico_desktop::{CaptureSession, PreviewScenario};
use plico_tree::prelude::*;

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct Fixture {
    count: u32,
}
struct Demo {
    count: u32,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        ui.request_animation_frame();
        let now_ms = ui.now().as_millis();
        column()
            .size_full()
            .background(Color::Literal(0xffffff))
            .show(ui, |ui| {
                text(format!("Count {} / time {now_ms}", self.count)).show(ui);
                if button("Increment").show(ui).clicked() {
                    self.count += 1;
                    ui.request_rebuild();
                }
            });
    }
}

fn create(fixture: Fixture) -> Demo {
    Demo {
        count: fixture.count,
    }
}

fn recipe(index: usize) -> PreviewScenario<Fixture> {
    serde_json::from_value(serde_json::json!({
        "viewport": {"width": if index == 1 { 360 } else { 320 }, "height": 240,
                     "scale": if index == 2 { 1.5 } else { 1.0 }},
        "state": {"count": index * 10},
        "steps": [{"after_ms": index * 31, "command": {"action":"click", "role":"button", "label":"Increment"}}],
        "time_ms": 200
    })).unwrap()
}
#[test]
#[ignore = "requires a working wgpu adapter"]
fn shared_renderer_resets_app_input_clock_viewport_and_survives_recipe_errors() {
    let expected: Vec<_> = (0..3)
        .map(|index| recipe(index).render_tree(create).unwrap())
        .collect();
    let mut session = CaptureSession::default();
    for index in [0, 1, 2, 2, 1, 0] {
        let actual = recipe(index).render_tree_in(&mut session, create).unwrap();
        assert_eq!(actual, expected[index], "recipe {index}");
    }
    for invalid in [
        r#"{"version":2}"#,
        r#"{"viewport":{"width":0}}"#,
        r#"{"steps":[{"command":{"action":"click","role":"button","label":"missing"}}]}"#,
    ] {
        let bad: PreviewScenario<Fixture> = serde_json::from_str(invalid).unwrap();
        assert!(bad.render_tree_in(&mut session, create).is_err());
        assert_eq!(
            recipe(0).render_tree_in(&mut session, create).unwrap(),
            expected[0]
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn recording_samples_in_order_and_matches_the_exact_end_snapshot() {
    fn scenario() -> PreviewScenario<Fixture> {
        serde_json::from_value(serde_json::json!({
            "viewport": {"width": 320, "height": 240, "scale": 1.25},
            "steps": [
                {"after_ms": 35, "command": {"action":"click", "role":"button", "label":"Increment"}},
                {"after_ms": 0, "command": {"action":"click", "role":"button", "label":"Increment"}}
            ],
            "time_ms": 78
        })).unwrap()
    }
    let mut frames = Vec::new();
    scenario()
        .record_tree_frames(20, create, |time, pixels| {
            frames.push((time.as_millis(), pixels));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        frames.iter().map(|(time, _)| *time).collect::<Vec<_>>(),
        [0, 50, 100, 113]
    );
    assert_eq!((frames[0].1.width(), frames[0].1.height()), (400, 300));
    assert_ne!(frames[0].1, frames[1].1);
    assert!(
        frames[3].1 == scenario().render_tree(create).unwrap(),
        "last frame differs from the exact-time screenshot"
    );
    let mut clipped = scenario();
    clipped.record_from_ms = 75;
    let mut tail = Vec::new();
    clipped
        .record_tree_frames(20, create, |time, pixels| {
            tail.push((time.as_millis(), pixels));
            Ok(())
        })
        .unwrap();
    assert!(
        tail == frames[2..],
        "the clip differs from the full recording"
    );
}

#[test]
fn recording_rejects_invalid_fps_before_initializing_a_renderer() {
    let result = PreviewScenario::<Fixture>::default().record_tree_frames(0, create, |_, _| {
        unreachable!("invalid FPS cannot emit frames")
    });
    assert!(matches!(
        result,
        Err(plico_desktop::PreviewError::RecordingFps { fps: 0 })
    ));
}

#[test]
fn recording_rejects_a_start_after_the_end_before_initializing_a_renderer() {
    let scenario = PreviewScenario::<Fixture> {
        time_ms: 100,
        record_from_ms: 101,
        ..Default::default()
    };
    let result = scenario.record_tree_frames(
        60,
        |_| -> Demo { unreachable!("invalid start cannot mount a view") },
        |_, _| unreachable!("invalid start cannot emit frames"),
    );
    assert!(matches!(
        result,
        Err(plico_desktop::PreviewError::RecordingStart {
            start_ms: 101,
            end_ms: 100
        })
    ));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn recording_reuses_identical_frames_without_changing_the_cadence() {
    struct Still;
    impl TreeView for Still {
        fn show(&mut self, ui: &mut Ui<'_>) {
            text("Hold").show(ui);
        }
    }
    let scenario = PreviewScenario::<()> {
        time_ms: 100,
        ..Default::default()
    };
    let mut session = CaptureSession::default();
    let mut frames = Vec::new();
    scenario
        .record_source_frames_in(
            &mut session,
            60,
            |(), clock| plico_tree::TreeSource::with_clock(Still, clock),
            |time, image| {
                frames.push((time, image));
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(frames.len(), 7);
    assert_eq!(frames[6].0.as_millis(), 100);
    assert!(frames[1..].iter().all(|(_, image)| image == &frames[0].1));
    assert_eq!(session.capture_reuse_stats().draws_and_readbacks, 1);
    assert_eq!(session.capture_reuse_stats().reused_frames, 6);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn shutter_samples_straddle_input_and_match_the_premultiplied_pixel_mean() {
    let scenario = |steps: serde_json::Value, tail_ms: u64| {
        serde_json::from_value::<PreviewScenario<Fixture>>(serde_json::json!({
            "viewport": {"width": 180, "height": 100},
            "steps": steps,
            "time_ms": tail_ms,
            "motion_blur": {"samples": 2}
        }))
        .unwrap()
    };
    let click = serde_json::json!([{"after_ms": 80, "command": {
        "action": "click", "role": "button", "label": "Increment"
    }}]);
    let mut session = CaptureSession::default();
    let before = scenario(serde_json::json!([]), 75)
        .render_tree_in(&mut session, create)
        .unwrap();
    let after = scenario(click.clone(), 20)
        .render_tree_in(&mut session, create)
        .unwrap();
    assert_ne!(before, after);
    let mut frames = Vec::new();
    scenario(click.clone(), 20)
        .record_tree_frames(10, create, |time, image| {
            frames.push((time, image));
            Ok(())
        })
        .unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].0.as_millis(), 100);
    for ((&pixel, &a), &b) in frames[1]
        .1
        .rgba()
        .iter()
        .zip(before.rgba())
        .zip(after.rgba())
    {
        assert_eq!(u16::from(pixel), (u16::from(a) + u16::from(b)).div_ceil(2));
    }
    let mut clipped = scenario(click, 20);
    clipped.record_from_ms = 81;
    clipped
        .record_tree_frames(10, create, |time, image| {
            assert_eq!(time, frames[1].0);
            assert!(
                image == frames[1].1,
                "the clipped shutter dropped an earlier sample"
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn invalid_shutters_fail_before_opening_a_renderer() {
    for (samples, shutter) in [(65, 0.), (1, -1.), (2, f64::NAN), (0, 361.)] {
        let scenario = PreviewScenario::<Fixture> {
            motion_blur: plico_desktop::MotionBlur {
                samples,
                shutter_degrees: shutter,
            },
            ..Default::default()
        };
        assert!(matches!(
            scenario.record_tree_frames(
                60,
                |_| -> Demo { panic!("invalid shutter started an app") },
                |_, _| unreachable!()
            ),
            Err(plico_desktop::PreviewError::InvalidMotionBlur)
        ));
    }
}
