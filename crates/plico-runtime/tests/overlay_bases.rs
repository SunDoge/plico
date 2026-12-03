//! MyGO ui/base.go (74c3f26d8725e839a611e7ce0ef38388a906db20).
use plico::prelude::*;
use plico::{Key, Style};
use plico_renderer::{Scene, SemanticRole, TextContext};
use plico_runtime::{HostView, Source, testing::Tester};

#[derive(Default)]
struct View {
    popover: PopoverState,
    dialog: ModalState,
    select: PopoverState,
    nested: PopoverState,
    nested_actions: u32,
    highlight: Option<Key>,
    value: u8,
    changes: u32,
    outside_clicks: u32,
    popover_dismissals: u32,
    rtl: bool,
}

impl HostView for View {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .align(Align::Start)
            .padding(16.)
            .gap(12.)
            .direction(if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            })
            .children(|cx| {
                let anchor = cx.popover_anchor("details");
                let anchor_button = button_base(cx, "Details")
                    .popover_anchor(anchor)
                    .expanded(self.popover.is_open())
                    .width(160.)
                    .height(26.)
                    .children(|cx| {
                        text(cx, "Details");
                    });
                if anchor_button.response.clicked() {
                    if self.popover.is_open() {
                        self.popover.close();
                    } else {
                        self.popover.open();
                    }
                    cx.request_rebuild();
                }
                if button(cx).text("Outside").width(150.).clicked() {
                    self.outside_clicks += 1;
                }
                if button(cx).text("Open dialog").width(150.).clicked() {
                    self.dialog.open();
                }
                let options = [
                    SelectOption::new("stable", 0, "Stable"),
                    SelectOption::new("beta", 1, "Beta").disabled(true),
                    SelectOption::new("nightly", 2, "Nightly"),
                ];
                if select_base(cx, &mut self.select, "Release", &mut self.value, &options)
                    .highlight(&mut self.highlight)
                    .trigger_style(Style {
                        width: Some(160.),
                        padding: 6.,
                        ..Default::default()
                    })
                    .children(
                        |cx, value| {
                            text!(cx, "Custom choice {value}");
                        },
                        |row, value, highlighted| {
                            row.padding(6.).children(|cx| {
                                text!(
                                    cx,
                                    "Custom row {value}{}",
                                    if highlighted { "*" } else { "" }
                                );
                            })
                        },
                    )
                    .changed()
                {
                    self.changes += 1;
                }
                button(cx).text("After select");
                let response = popover_base(cx, anchor, &mut self.popover)
                    .title("Details panel")
                    .anchor_gap(5.)
                    .panel_style(Style {
                        width: Some(92.),
                        height: Some(72.),
                        ..Default::default()
                    })
                    .children(|cx| {
                        text(cx, "Custom contents");
                    });
                if response.dismissed() {
                    self.popover_dismissals += 1;
                    cx.request_rebuild();
                }
                dialog_base(cx, &mut self.dialog)
                    .title("Custom dialog")
                    .backdrop_style(Style {
                        background: Some(Color::Literal(0)),
                        opacity: 0.25,
                        ..Default::default()
                    })
                    .panel_style(Style {
                        width: Some(240.),
                        padding: 20.,
                        background: Some(Color::Surface),
                        ..Default::default()
                    })
                    .children(|cx| {
                        button(cx).text("Confirm");
                        let anchor = cx.popover_anchor("nested detail");
                        if button_base(cx, "Nested details")
                            .popover_anchor(anchor)
                            .expanded(self.nested.is_open())
                            .height(26.)
                            .children(|cx| {
                                text(cx, "Nested details");
                            })
                            .response
                            .clicked()
                        {
                            self.nested.open();
                        }
                        popover_base(cx, anchor, &mut self.nested)
                            .title("Inside dialog")
                            .anchor_gap(25.)
                            .children(|cx| {
                                if button(cx).text("Nested command").clicked() {
                                    self.nested_actions += 1;
                                }
                            });
                    });
            });
    }
}

fn tester() -> Tester<View> {
    Tester::new(View::default(), 500, 340).unwrap()
}

#[test]
fn popover_keeps_focus_and_passes_outside_press_to_its_target() {
    let mut ui = tester();
    ui.click("Details").unwrap();
    let trigger = ui.find("Details").unwrap();
    assert_eq!(ui.snapshot().focus, Some(trigger.id));
    let panel = ui
        .get_by_role(SemanticRole::Dialog, "Details panel")
        .unwrap();
    assert_eq!(trigger.controls, [panel.id]);
    assert_eq!(panel.bounds[0], trigger.bounds[0]);
    assert_eq!(panel.bounds[1] - trigger.bounds[3], 5.);

    // Empty panel area blocks an underlying control, while a press outside
    // is delivered to the underlying button all the way through release.
    let outside = ui.find("Outside").unwrap();
    let y = f64::from(outside.bounds[1] + outside.bounds[3]) * 0.5;
    let x = f64::from(outside.bounds[0]) + 5.;
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert!(ui.view().popover.is_open());
    assert_eq!(ui.view().outside_clicks, 0);

    let opener = ui.find("Open dialog").unwrap();
    let x = f64::from(opener.bounds[0] + opener.bounds[2]) * 0.5;
    let y = f64::from(opener.bounds[1] + opener.bounds[3]) * 0.5;
    let right = f64::from(panel.bounds[2]);
    assert!(right < f64::from(opener.bounds[2]));
    let x = x.max((right + f64::from(opener.bounds[2])) * 0.5);
    ui.press_at(x, y).unwrap();
    assert!(!ui.view().popover.is_open());
    assert_eq!(ui.view().popover_dismissals, 1);
    ui.release_at(x, y).unwrap();
    assert!(ui.view().dialog.is_open());

    ui.key("Escape").unwrap();
    ui.click("Details").unwrap();
    ui.key("Escape").unwrap();
    assert!(!ui.view().popover.is_open());
    assert_eq!(ui.view().popover_dismissals, 2);
}

#[test]
fn unstyled_dialog_is_centered_and_isolates_its_backdrop() {
    let mut ui = tester();
    ui.click("Open dialog").unwrap();
    let panel = ui
        .get_by_role(SemanticRole::Dialog, "Custom dialog")
        .unwrap();
    assert_eq!(panel.states.modal, Some(true));
    assert_eq!(panel.bounds[0] + panel.bounds[2], 500.);
    assert_eq!(panel.bounds[1] + panel.bounds[3], 340.);
    assert_eq!(ui.snapshot().focus, Some(ui.find("Confirm").unwrap().id));
    let [x, y] = [18., 60.];
    ui.press_at(x, y).unwrap();
    assert!(ui.view().dialog.is_open());
    ui.release_at(x, y).unwrap();
    assert!(!ui.view().dialog.is_open());
    assert_eq!(ui.view().outside_clicks, 0);
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find("Open dialog").unwrap().id)
    );
}

#[test]
fn custom_select_keeps_trigger_focus_and_exposes_the_selected_value() {
    let mut ui = tester();
    let trigger = ui.get_by_role(SemanticRole::ComboBox, "Release").unwrap();
    assert_eq!(trigger.value.as_deref(), Some("Stable"));
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(trigger.id));
    ui.key("ArrowDown").unwrap();
    let list = ui.get_by_role(SemanticRole::ListBox, "Release").unwrap();
    assert!(list.bounds[2] - list.bounds[0] >= trigger.bounds[2] - trigger.bounds[0]);
    ui.find("Custom row 0*").unwrap();
    ui.key("ArrowDown").unwrap();
    let nightly = ui.get_by_role(SemanticRole::Option, "Nightly").unwrap();
    assert_eq!(
        ui.find("Release").unwrap().active_descendant,
        Some(nightly.id)
    );
    assert_eq!(ui.snapshot().focus, Some(trigger.id));
    assert_eq!(nightly.states.set_position, Some(3));
    ui.find("Custom row 2*").unwrap();
    ui.key("Space").unwrap();
    assert_eq!(ui.view().value, 2);
    assert_eq!(ui.view().changes, 1);
    assert_eq!(
        ui.find("Release").unwrap().value.as_deref(),
        Some("Nightly")
    );
    assert!(!ui.view().select.is_open());

    ui.update_view(|state| state.highlight = Some(Key::Static("stable")))
        .unwrap();
    ui.key("ArrowUp").unwrap();
    let stable = ui.get_by_role(SemanticRole::Option, "Stable").unwrap();
    assert_eq!(
        ui.find("Release").unwrap().active_descendant,
        Some(stable.id)
    );
    ui.key("Tab").unwrap();
    assert!(!ui.view().select.is_open());
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find("After select").unwrap().id)
    );
    assert_eq!(ui.view().changes, 1);
}

#[test]
fn bare_popover_aligns_to_logical_start() {
    let mut ui = tester();
    ui.update_view(|state| {
        state.rtl = true;
        state.popover.open();
    })
    .unwrap();
    let panel = ui
        .get_by_role(SemanticRole::Dialog, "Details panel")
        .unwrap();
    assert_eq!(panel.bounds[2], ui.find("Details").unwrap().bounds[2]);
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|n| n.rect == panel.bounds && n.paint.background.is_none())
    );
}

#[test]
fn passive_popup_inside_a_dialog_can_take_focus_beyond_the_dialog_bounds() {
    let mut ui = tester();
    ui.click("Open dialog").unwrap();
    ui.click("Nested details").unwrap();
    let panel = ui
        .get_by_role(SemanticRole::Dialog, "Custom dialog")
        .unwrap();
    let command = ui.find("Nested command").unwrap();
    assert!(command.bounds[1] > panel.bounds[3]);
    ui.click("Nested command").unwrap();
    assert_eq!(ui.view().nested_actions, 1);
    assert_eq!(ui.snapshot().focus, Some(command.id));
    ui.key("Escape").unwrap();
    assert!(!ui.view().nested.is_open());
    assert!(ui.view().dialog.is_open());
}

struct ConcurrentPopovers {
    first: PopoverState,
    second: PopoverState,
    nested: Option<PopoverState>,
    unrelated_width: f32,
}

impl ConcurrentPopovers {
    fn new(nested: bool) -> Self {
        let mut open = PopoverState::default();
        open.open();
        Self {
            first: open.clone(),
            second: open.clone(),
            nested: nested.then_some(open),
            unrelated_width: 40.,
        }
    }
}

impl HostView for ConcurrentPopovers {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let first = cx.popover_anchor("first");
        let second = cx.popover_anchor("second");
        column(cx).width(self.unrelated_width).height(12.).end();
        button_base(cx, "First anchor")
            .popover_anchor(first)
            .absolute(20., 30.)
            .width(80.)
            .height(24.)
            .children(|cx| {
                text(cx, "First");
            });
        button_base(cx, "Second anchor")
            .popover_anchor(second)
            .absolute(280., 170.)
            .width(40.)
            .height(24.)
            .children(|cx| {
                text(cx, "Second");
            });
        let panel = Style {
            width: Some(110.),
            height: Some(70.),
            max_height: Some(70.),
            ..Default::default()
        };
        popover_base(cx, first, &mut self.first)
            .title("First panel")
            .anchor_gap(5.)
            .panel_style(panel)
            .children(|cx| {
                if let Some(nested) = &mut self.nested {
                    let anchor = cx.popover_anchor("nested");
                    button_base(cx, "Nested anchor")
                        .popover_anchor(anchor)
                        .height(24.)
                        .children(|cx| {
                            text(cx, "Nested");
                        });
                    popover_base(cx, anchor, nested)
                        .title("Nested panel")
                        .anchor_gap(5.)
                        .panel_style(panel)
                        .children(|cx| {
                            text(cx, "Nested contents");
                        });
                }
            });
        popover_base(cx, second, &mut self.second)
            .title("Second panel")
            .anchor_gap(5.)
            .panel_style(panel)
            .children(|cx| {
                text(cx, "Second contents");
            });
    }
}

#[test]
fn independent_popovers_share_placement_and_flip_at_the_viewport_edge() {
    let mut source = Source::new(ConcurrentPopovers::new(false));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (340, 220), 1.)
        .unwrap();
    let semantics = source.semantics();
    let panel = |name| {
        semantics
            .node_by_role(SemanticRole::Dialog, name, None)
            .unwrap()
            .bounds
    };
    assert_eq!(panel("First panel"), [20., 59., 130., 129.]);
    let second = panel("Second panel");
    assert_eq!(second[3], 165.);
    assert!(second[0] < 280. && second[2] <= 340.);
    let work = source.frame_diagnostics().backend;
    assert_eq!(work.layout_runs, 3);
    assert!(work.flatten_visits < 3 * source.placed_nodes().len());
}

#[test]
fn nested_popover_uses_its_anchors_final_position() {
    let mut source = Source::new(ConcurrentPopovers::new(true));
    source
        .render_frame(&mut Scene::new(), &mut TextContext::new(), (340, 300), 1.)
        .unwrap();
    let semantics = source.semantics();
    let anchor = semantics
        .node_by_role(SemanticRole::Button, "Nested anchor", None)
        .unwrap();
    let panel = semantics
        .node_by_role(SemanticRole::Dialog, "Nested panel", None)
        .unwrap();
    assert!(anchor.bounds[1] >= 59.);
    assert_eq!(panel.bounds[1], anchor.bounds[3] + 5.);
}

#[test]
fn unrelated_geometry_does_not_remeasure_popovers_with_identical_constraints() {
    let mut source = Source::new(ConcurrentPopovers::new(false));
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (340, 220), 1.)
        .unwrap();
    source.update(|view| view.unrelated_width = 80.);
    source
        .render_frame(&mut scene, &mut text, (340, 220), 1.)
        .unwrap();
    assert_eq!(source.frame_diagnostics().backend.layout_runs, 1);
    let semantics = source.semantics();
    let panel = semantics
        .node_by_role(SemanticRole::Dialog, "First panel", None)
        .unwrap();
    assert_eq!(panel.bounds, [20., 59., 130., 129.]);
}
