use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

#[derive(Default)]
struct Demo {
    selected: usize,
    custom: usize,
    equal: bool,
    direction: Direction,
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width_percent(100.)
            .padding(20)
            .gap(8)
            .align(Align::Start)
            .children(|cx| {
                let control = segmented_control(
                    cx,
                    &mut self.selected,
                    &["Light", "Dark", "System settings"],
                )
                .label("Appearance")
                .direction(self.direction);
                if self.equal {
                    control.fill_equally().changed();
                } else {
                    control.changed();
                }
                segmented_base(cx, &mut self.custom, 3)
                    .label("View")
                    .track(|layout| layout.padding(3).gap(2))
                    .fill_equally()
                    .width(120.)
                    .children(|cx, segments| {
                        for (index, label) in ["List", "Grid", "Columns"].into_iter().enumerate() {
                            segments
                                .segment(cx, index, label)
                                .disabled(index == 1)
                                .style(|face| face.padding(4).radius(6.))
                                .children(|cx| {
                                    text(cx, if index == 0 { "1" } else { "2" });
                                });
                        }
                    });
                button(cx).text("After");
            });
    }
}

fn radio(ui: &Tester<Demo>, label: &str) -> plico_renderer::SemanticNode {
    ui.get_by_role(SemanticRole::RadioButton, label).unwrap()
}

fn width(node: &plico_renderer::SemanticNode) -> f32 {
    node.bounds[2] - node.bounds[0]
}

#[test]
fn shares_width_with_long_labels_without_changing_focus_or_hit_testing() {
    let mut ui = Tester::new(
        Demo {
            equal: true,
            ..Default::default()
        },
        520,
        260,
    )
    .unwrap();
    let track = ui
        .get_by_role(SemanticRole::RadioGroup, "Appearance")
        .unwrap();
    assert_eq!(width(&track), 480.);
    let light = radio(&ui, "Light");
    let dark = radio(&ui, "Dark");
    let system = radio(&ui, "System settings");
    assert!(
        (width(&light) - width(&dark)).abs() <= 1.,
        "{:?}",
        [light.bounds, dark.bounds, system.bounds]
    );
    assert!((width(&light) - width(&system)).abs() <= 1.);
    assert!(track.bounds[2] - system.bounds[2] <= 4.);

    ui.press_at(
        f64::from(dark.bounds[2] - 6.),
        f64::from(dark.bounds[1] + width(&dark).min(12.)),
    )
    .unwrap();
    ui.release_at(
        f64::from(dark.bounds[2] - 6.),
        f64::from(dark.bounds[1] + width(&dark).min(12.)),
    )
    .unwrap();
    assert_eq!(ui.view().selected, 1);
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().selected, 2);
    assert_eq!(ui.snapshot().focus, Some(system.id));

    ui.resize(180, 260).unwrap();
    let narrow_system = radio(&ui, "System settings");
    assert_eq!(narrow_system.id, system.id);
    assert!((width(&radio(&ui, "Light")) - width(&narrow_system)).abs() <= 1.);
    assert!(narrow_system.bounds[2] <= 160.);

    ui.resize(520, 260).unwrap();
    ui.update_view(|demo| demo.equal = false).unwrap();
    assert!(width(&radio(&ui, "System settings")) > width(&radio(&ui, "Dark")) + 20.);
}

#[test]
fn custom_segments_skip_disabled_items_and_one_tab_stop_enters_the_selection() {
    let mut ui = Tester::new(
        Demo {
            direction: Direction::Rtl,
            ..Default::default()
        },
        400,
        260,
    )
    .unwrap();
    let group = ui.get_by_role(SemanticRole::RadioGroup, "View").unwrap();
    assert_eq!(width(&group), 120.);
    let list = radio(&ui, "List");
    let grid = radio(&ui, "Grid");
    let columns = radio(&ui, "Columns");
    assert!(grid.disabled);
    assert!(
        (width(&list) - width(&grid)).abs() <= 1.,
        "{:?}",
        [list.bounds, grid.bounds, columns.bounds]
    );
    assert!((width(&list) - width(&columns)).abs() <= 1.);
    ui.execute(Command::Focus {
        role: "radio".into(),
        label: "Light".into(),
        occurrence: None,
    })
    .unwrap();
    assert!(radio(&ui, "Dark").bounds[0] < radio(&ui, "Light").bounds[0]);
    ui.key("ArrowLeft").unwrap();
    assert_eq!(ui.view().selected, 1);
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(list.id));
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().custom, 2);
    assert_eq!(ui.snapshot().focus, Some(columns.id));
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(ui.find("After").unwrap().id));
    ui.execute(Command::Focus {
        role: "radio".into(),
        label: "List".into(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(ui.snapshot().focus, Some(list.id));
    assert_eq!(ui.view().custom, 2);
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(ui.find("After").unwrap().id));
    ui.dispatch_event(plico_renderer::UiEvent::Key(
        plico_renderer::KeyEvent::logical(
            plico_renderer::KeyPhase::Down,
            "Tab",
            plico::Modifiers::SHIFT,
        ),
    ))
    .unwrap();
    assert_eq!(ui.snapshot().focus, Some(columns.id));
}
