use plico::prelude::*;
use plico_renderer::{SemanticRole, UiEvent};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

struct PaneDemo {
    value: f32,
    vertical: bool,
    percent: bool,
    second: bool,
    direction: Direction,
    limits: SplitLimits,
    gap: Option<f32>,
    width: f32,
}

impl Default for PaneDemo {
    fn default() -> Self {
        Self {
            value: 110.,
            vertical: false,
            percent: false,
            second: false,
            direction: Direction::Ltr,
            limits: SplitLimits::default(),
            gap: None,
            width: 240.,
        }
    }
}

impl HostView for PaneDemo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        // The containing box is intentionally much narrower than the window.
        column(cx)
            .width(290.)
            .direction(self.direction)
            .padding(16.)
            .children(|cx| {
                let mut split = split_pane(cx, &mut self.value)
                    .width(self.width)
                    .height(180.)
                    .limits(self.limits)
                    .reset(if self.percent { 60. } else { 115. });
                if self.vertical {
                    split = split.vertical();
                }
                if self.percent {
                    split = split.percent();
                }
                if self.second {
                    split = split.second();
                }
                if let Some(gap) = self.gap {
                    split = split.gap(gap);
                }
                split.panes(
                    |cx| {
                        column(cx)
                            .width_percent(100.)
                            .height_percent(100.)
                            .background(Color::Accent)
                            .children(|cx| {
                                button(cx).text("First");
                            });
                    },
                    |cx| {
                        column(cx)
                            .width_percent(100.)
                            .height_percent(100.)
                            .background(Color::Panel)
                            .children(|cx| {
                                button(cx).text("Second");
                            });
                    },
                );
            });
    }
}

fn fixture(view: PaneDemo) -> Tester<PaneDemo> {
    let mut ui = Tester::new(view, 720, 400).unwrap();
    ui.settle().unwrap();
    ui
}

fn divider(ui: &Tester<PaneDemo>) -> plico_renderer::SemanticNode {
    ui.get_by_role(SemanticRole::Separator, "Divider").unwrap()
}

fn coordinate(bounds: [f32; 4], axis: usize) -> f64 {
    f64::from((bounds[axis] + bounds[axis + 2]) * 0.5)
}

#[test]
fn divider_is_in_logical_tab_order_and_grid_size_uses_its_own_container() {
    let mut ui = fixture(PaneDemo::default());
    let handle = divider(&ui);
    assert_eq!(handle.min_numeric_value, Some(40.));
    assert_eq!(handle.max_numeric_value, Some(199.));
    assert_eq!(handle.bounds[2] - handle.bounds[0], 6.);
    assert!(
        (coordinate(handle.bounds, 0) - 126.5).abs() <= 0.5,
        "{:?}",
        handle.bounds
    );
    let painted_panes = ui
        .placed_nodes()
        .iter()
        .filter(|node| {
            node.rect[3] - node.rect[1] == 180.
                && node.rect[2] - node.rect[0] > 6.
                && node.paint.background.is_some()
        })
        .collect::<Vec<_>>();
    assert_eq!(painted_panes.len(), 2);
    assert_eq!(painted_panes[1].rect[0] - painted_panes[0].rect[2], 1.);
    let first = ui.get_by_role(SemanticRole::Button, "First").unwrap().id;
    let second = ui.get_by_role(SemanticRole::Button, "Second").unwrap().id;
    for target in [first, handle.id, second] {
        ui.key("Tab").unwrap();
        assert_eq!(ui.snapshot().focus, Some(target));
    }
    ui.execute(Command::Focus {
        role: "separator".into(),
        label: "Divider".into(),
        occurrence: None,
    })
    .unwrap();
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().value, 120.);
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().value, 120.);
    ui.execute(Command::SetValue {
        label: "Divider".into(),
        value: 182.5,
    })
    .unwrap();
    assert_eq!(ui.view().value, 182.5);
}

#[test]
fn grip_overlaps_both_panes_and_drag_keeps_overshoot_until_the_pointer_returns() {
    let mut ui = fixture(PaneDemo::default());
    let handle = divider(&ui);
    let x = f64::from(handle.bounds[2] - 0.5);
    let y = coordinate(handle.bounds, 1);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 200., y).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::EwResize);
    assert_eq!(ui.view().value, 199.);
    ui.execute(Command::PointerLeave).unwrap();
    ui.move_pointer(x + 100., y).unwrap();
    assert_eq!(ui.view().value, 199.);
    ui.move_pointer(x + 75., y).unwrap();
    assert_eq!(ui.view().value, 185.);
    ui.release_at(x + 70., y).unwrap();
    assert_eq!(ui.view().value, 180.);
}

#[test]
fn percent_second_rtl_and_limits_share_one_divider() {
    let mut ui = fixture(PaneDemo {
        value: 50.,
        percent: true,
        second: true,
        direction: Direction::Rtl,
        limits: SplitLimits {
            first_min: 70.,
            second_max: 110.,
            ..Default::default()
        },
        gap: Some(12.),
        ..Default::default()
    });
    let handle = divider(&ui);
    assert_eq!(handle.bounds[2] - handle.bounds[0], 12.);
    assert_eq!(handle.numeric_value, Some(118.));
    assert_eq!(
        ui.view().value,
        50.,
        "layout preserves the requested percentage"
    );
    ui.execute(Command::Focus {
        role: "separator".into(),
        label: "Divider".into(),
        occurrence: None,
    })
    .unwrap();
    ui.key("ArrowLeft").unwrap();
    assert_eq!(divider(&ui).numeric_value, Some(128.));
    assert!((ui.view().value - 100. / 228. * 100.).abs() < 0.001);
    let handle = divider(&ui);
    let x = coordinate(handle.bounds, 0);
    let y = coordinate(handle.bounds, 1);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert_eq!(
        ui.view().value,
        60.,
        "reset keeps the requested share beyond the displayed limit"
    );
    assert_eq!(divider(&ui).numeric_value, Some(118.));
}

#[test]
fn vertical_split_uses_down_as_increase_and_exposes_the_numeric_step() {
    let mut ui = fixture(PaneDemo {
        vertical: true,
        value: 90.,
        ..Default::default()
    });
    let handle = divider(&ui);
    assert_eq!(handle.bounds[3] - handle.bounds[1], 6.);
    assert_eq!(handle.numeric_value_step, Some(10.));
    ui.move_to("Divider").unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::NsResize);
    ui.execute(Command::Focus {
        role: "separator".into(),
        label: "Divider".into(),
        occurrence: None,
    })
    .unwrap();
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().value, 100.);
    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    ui.execute(Command::SetValue {
        label: "Divider".into(),
        value: 85.5,
    })
    .unwrap();
    assert_eq!(ui.view().value, 85.5);
}

#[test]
fn passive_resize_preserves_the_requested_binding_and_recovers_it() {
    let mut ui = fixture(PaneDemo {
        value: 160.,
        ..Default::default()
    });
    assert_eq!(divider(&ui).numeric_value, Some(160.));
    ui.update_view(|view| view.width = 180.).unwrap();
    ui.settle().unwrap();
    assert_eq!(divider(&ui).numeric_value, Some(139.));
    assert_eq!(ui.view().value, 160.);
    ui.update_view(|view| view.width = 240.).unwrap();
    ui.settle().unwrap();
    assert_eq!(divider(&ui).numeric_value, Some(160.));
}

#[test]
fn a_nested_split_uses_the_resized_parent_pane_as_its_space() {
    struct Nested {
        outer: f32,
        inner: f32,
    }

    impl HostView for Nested {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            split_pane(cx, &mut self.outer)
                .width(460.)
                .height(130.)
                .panes(
                    |_| {},
                    |cx| {
                        split_pane(cx, &mut self.inner)
                            .width(Length::Percent(100.))
                            .height(Length::Percent(100.))
                            .panes(|_| {}, |_| {});
                    },
                );
        }
    }

    let mut ui = Tester::new(
        Nested {
            outer: 180.,
            inner: 90.,
        },
        900,
        320,
    )
    .unwrap();
    ui.settle().unwrap();
    let inner = ui
        .snapshot()
        .nodes
        .into_iter()
        .find(|node| node.role == SemanticRole::Separator && node.numeric_value == Some(90.))
        .unwrap();
    assert_eq!(inner.max_numeric_value, Some(238.));
    let x = coordinate(inner.bounds, 0);
    let y = coordinate(inner.bounds, 1);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    ui.key("End").unwrap();
    assert_eq!(ui.view().inner, 238.);
    assert_eq!(ui.view().outer, 180.);
    ui.update_view(|view| view.outer = 240.).unwrap();
    ui.settle().unwrap();
    let inner = ui
        .snapshot()
        .nodes
        .into_iter()
        .find(|node| node.role == SemanticRole::Separator && node.id == inner.id)
        .unwrap();
    assert_eq!(inner.numeric_value, Some(178.));
    assert_eq!(ui.view().inner, 238.);
}
