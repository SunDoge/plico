#![cfg(feature = "wgpu")]

use plico_desktop::{CaptureSession, PreviewError, PreviewScenario};
use plico_tree::prelude::*;

struct View {
    clicked: bool,
}

impl TreeView for View {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let color = if self.clicked && ui.now().as_millis() == 90 {
            Color::Literal(0x1565aa)
        } else {
            Color::Literal(0xd1432e)
        };
        column().size_full().background(color).show(ui, |ui| {
            if button("Toggle").height(28.).show(ui).clicked() {
                self.clicked = !self.clicked;
            }
        });
    }
}

fn scenario(steps: serde_json::Value, tail: u64) -> PreviewScenario<bool> {
    serde_json::from_value(serde_json::json!({
        "viewport": {"width": 120, "height": 100},
        "steps": steps,
        "time_ms": tail
    }))
    .unwrap()
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn preview_tree_replays_pointer_and_semantic_commands_at_virtual_time() {
    let mut session = CaptureSession::default();
    let at_90 = scenario(serde_json::json!([]), 90)
        .render_tree_in(&mut session, |_| View { clicked: true });
    // The expected state and timestamp can also be reached without input.
    let at_90 = at_90.unwrap();
    assert_eq!(
        *at_90.rgba().as_chunks::<4>().0.last().unwrap(),
        [21, 101, 170, 255]
    );
    for action in ["click", "pointer_click"] {
        let frame = scenario(
            serde_json::json!([{"after_ms": 40, "command": {
                "action": action,
                "role": "button",
                "label": "Toggle"
            }}]),
            50,
        )
        .render_tree_in(&mut session, |_| View { clicked: false })
        .unwrap();
        assert_eq!(
            frame.rgba().as_chunks::<4>().0.last(),
            at_90.rgba().as_chunks::<4>().0.last(),
            "background after {action}"
        );
    }
    let error = scenario(
        serde_json::json!([{"command": {"action": "click", "role": "button", "label": "missing"}}]),
        0,
    )
    .render_tree_in(&mut session, |_| View { clicked: false });
    assert!(matches!(error, Err(PreviewError::Input { .. })));
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn recording_tree_applies_scripted_input_and_matches_final_capture() {
    let recipe = || {
        scenario(
            serde_json::json!([{"after_ms": 40, "command": {
                "action": "click",
                "role": "button",
                "label": "Toggle"
            }}]),
            50,
        )
    };
    let mut frames = Vec::new();
    recipe()
        .record_tree_frames(
            20,
            |_| View { clicked: false },
            |time, frame| {
                frames.push((time.as_millis(), frame));
                Ok(())
            },
        )
        .unwrap();

    assert_eq!(
        frames.iter().map(|(time, _)| *time).collect::<Vec<_>>(),
        [0, 50, 90]
    );
    assert_ne!(frames[0].1, frames[2].1);
    assert_eq!(
        frames[2].1,
        recipe().render_tree(|_| View { clicked: false }).unwrap()
    );
}
