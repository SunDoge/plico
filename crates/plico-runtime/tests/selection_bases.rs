//! Custom-faced selection controls, following MyGO ui/base.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20.
use plico::prelude::*;
use plico_renderer::{SemanticRole, SemanticToggleState};
use plico_runtime::{HostView, testing::Tester};

struct Controls {
    on: bool,
    checked: bool,
    state: CheckState,
    value: f64,
    vertical: bool,
    rtl: bool,
    disabled: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            on: false,
            checked: false,
            state: CheckState::Mixed,
            value: 50.,
            vertical: false,
            rtl: false,
            disabled: false,
        }
    }
}

impl HostView for Controls {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .gap(8.)
            .direction(if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            })
            .children(|cx| {
                switch_base(cx, "Wi-Fi", &mut self.on).children(|cx, state| {
                    text(cx, if state.checked() { "Online" } else { "Offline" });
                });
                checkbox_base(cx, "Cache", &mut self.checked)
                    .disabled(self.disabled)
                    .children(|cx, state| {
                        text(cx, if state.checked() { "Cached" } else { "Clear" });
                    });
                checkbox_state_base(cx, "Select all", &mut self.state).children(|cx, state| {
                    text(
                        cx,
                        match state.check_state() {
                            CheckState::Off => "None",
                            CheckState::On => "All",
                            CheckState::Mixed => "Some",
                        },
                    );
                });
                slider_base(cx, "Gain", &mut self.value, 0. ..=100.)
                    .step(5.)
                    .vertical(self.vertical)
                    .width(if self.vertical { 30. } else { 120. })
                    .height(if self.vertical { 120. } else { 30. })
                    .padding(10.)
                    .children(|cx, response| {
                        text!(cx, "Gain face {:.0}", response.value());
                    });
            });
    }
}

#[test]
fn hovering_custom_toggles_keeps_their_faces_unadorned() {
    let mut ui = Tester::new(Controls::default(), 300, 260).unwrap();
    for label in ["Cache", "Wi-Fi", "Select all"] {
        ui.move_to(label).unwrap();
        assert!(
            ui.placed_nodes()
                .iter()
                .all(|node| node.paint.widget.is_none()),
            "default indicator appeared while hovering {label}"
        );
    }
}

#[test]
fn custom_toggle_faces_receive_the_new_state_and_keep_native_semantics() {
    let mut ui = Tester::new(Controls::default(), 300, 260).unwrap();
    let checked =
        |ui: &Tester<Controls>, role, label| ui.get_by_role(role, label).unwrap().states.checked;

    assert_eq!(
        checked(&ui, SemanticRole::CheckBox, "Select all"),
        Some(SemanticToggleState::Mixed)
    );
    ui.find("Some").unwrap();
    assert!(
        ui.placed_nodes()
            .iter()
            .all(|node| node.paint.widget.is_none())
    );
    assert!(ui.placed_nodes().iter().all(|node| {
        !matches!(
            node.paint.text.as_deref(),
            Some("Wi-Fi" | "Cache" | "Select all" | "Gain")
        )
    }));
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(ui.find("Wi-Fi").unwrap().id));
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|node| node.paint.outline_width > 0.)
    );
    ui.key("Space").unwrap();
    assert!(ui.view().on);
    ui.find("Online").unwrap();
    assert_eq!(
        checked(&ui, SemanticRole::Switch, "Wi-Fi"),
        Some(SemanticToggleState::On)
    );

    let [left, top, right, bottom] = ui.find("Clear").unwrap().bounds.map(f64::from);
    let point = ((left + right) / 2., (top + bottom) / 2.);
    ui.press_at(point.0, point.1).unwrap();
    ui.release_at(point.0, point.1).unwrap();
    assert!(ui.view().checked);
    ui.find("Cached").unwrap();
    ui.update_view(|view| view.disabled = true).unwrap();
    let [left, top, right, bottom] = ui.find("Cache").unwrap().bounds.map(f64::from);
    let point = ((left + right) / 2., (top + bottom) / 2.);
    ui.press_at(point.0, point.1).unwrap();
    ui.release_at(point.0, point.1).unwrap();
    assert!(ui.view().checked);
    assert!(ui.find("Cache").unwrap().disabled);

    ui.click("Select all").unwrap();
    assert_eq!(ui.view().state, CheckState::On);
    ui.find("All").unwrap();
    ui.key("Space").unwrap();
    assert_eq!(ui.view().state, CheckState::Off);
    ui.find("None").unwrap();
    assert_eq!(
        checked(&ui, SemanticRole::CheckBox, "Select all"),
        Some(SemanticToggleState::Off)
    );
}

#[test]
fn slider_mouse_and_keyboard_use_the_padded_content_box_and_direction() {
    for (vertical, rtl, expected) in [(false, false, 25.), (false, true, 75.), (true, false, 75.)] {
        let mut ui = Tester::new(
            Controls {
                vertical,
                rtl,
                ..Default::default()
            },
            300,
            260,
        )
        .unwrap();
        let gain = ui.get_by_role(SemanticRole::Slider, "Gain").unwrap();
        assert_eq!(gain.numeric_value, Some(50.));
        assert_eq!(gain.states.slider_vertical, Some(vertical));
        assert_eq!(gain.min_numeric_value, Some(0.));
        assert_eq!(gain.max_numeric_value, Some(100.));
        let [left, top, right, bottom] = gain.bounds.map(f64::from);
        let (x, y) = if vertical {
            ((left + right) / 2., top + 35.)
        } else {
            (left + 35., (top + bottom) / 2.)
        };
        ui.press_at(x, y).unwrap();
        ui.release_at(x, y).unwrap();
        assert_eq!(ui.view().value, expected, "vertical={vertical}, rtl={rtl}");
        ui.find(&format!("Gain face {expected:.0}")).unwrap();
        ui.key(if vertical { "ArrowUp" } else { "ArrowRight" })
            .unwrap();
        let after_arrow = expected + if rtl { -5. } else { 5. };
        assert_eq!(ui.view().value, after_arrow);
        ui.key("PageDown").unwrap();
        assert_eq!(ui.view().value, after_arrow - 10.);
        ui.key("Home").unwrap();
        assert_eq!(ui.view().value, 0.);
        ui.key("End").unwrap();
        assert_eq!(ui.view().value, 100.);
    }
}
