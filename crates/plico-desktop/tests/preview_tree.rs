#![cfg(feature = "wgpu")]

use plico_desktop::{CaptureSession, PreviewError, PreviewScenario};
use plico_tree::prelude::*;

struct View {
    clicked: bool,
}

impl TreeView for View {
    fn show(&mut self, ui: &mut Ui<'_>) {
        // Reading the virtual clock alone does not invalidate a retained view.
        ui.request_animation_frame();
        let color = if self.clicked && ui.now().as_millis() == 90 {
            Color::Literal(0x1565aa)
        } else {
            Color::Literal(0xd1432e)
        };
        column().size_full().background(color).show(ui, |ui| {
            button("Toggle")
                .height(28.)
                .toggle_on_click(&mut self.clicked)
                .show(ui);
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

fn toggle(action: &str) -> PreviewScenario<bool> {
    scenario(
        serde_json::json!([{"after_ms": 40, "command": {
            "action": action,
            "role": "button",
            "label": "Toggle"
        }}]),
        50,
    )
}

#[plico_test::gpu]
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
        let frame = toggle(action)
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

#[plico_test::gpu]
fn recording_tree_applies_scripted_input_and_matches_final_capture() {
    let recipe = || toggle("click");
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

#[test]
fn command_payloads_stay_flat_and_reject_unknown_fields() {
    use plico_desktop::testing::Command;
    use serde_json::{from_value, json, to_value};
    let check = |mut wire: serde_json::Value| {
        let command: Command = from_value(wire.clone()).unwrap();
        assert_eq!(to_value(command).unwrap(), wire);
        wire["typo"] = json!(0);
        assert!(from_value::<Command>(wire).is_err());
    };
    for action in ["click", "pointer_click", "secondary_click", "focus"] {
        check(json!({"action":action,"role":"button","label":"OK","occurrence":1}));
    }
    for action in ["pointer_move", "pointer_down", "pointer_up"] {
        check(json!({"action":action,"x":1.5,"y":3.0}));
    }
}
