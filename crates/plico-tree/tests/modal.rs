use std::time::Duration;

use plico::Motion;
use plico_renderer::{
    FrameSource, GesturePhase, ImeEvent, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, PointerProperties, SemanticRole, TabletPadControl, TabletPadEvent, UiEvent,
    WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    outer: bool,
    nested: bool,
    locked: bool,
    empty: bool,
    background: usize,
    name: String,
    shows: usize,
    pad_events: Vec<TabletPadControl>,
}

impl TreeView for Demo {
    fn on_tablet_pad(&mut self, event: TabletPadEvent) -> bool {
        self.pad_events.push(event.control);
        true
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        scroll().width(150.).height(88.).padding(8.).show(ui, |ui| {
            if button("Open").show(ui).clicked() {
                self.outer = true;
            }
            if button("Background").show(ui).clicked() {
                self.background += 1;
            }
            if modal("Outer", self.outer)
                .dismiss_on_backdrop(!self.locked)
                .dismiss_on_escape(!self.locked)
                .show(ui, |ui| {
                    if self.empty {
                        text("Only text").show(ui);
                    } else {
                        text_input("Project name", &mut self.name).show(ui);
                        if button("Open nested").show(ui).clicked() {
                            self.nested = true;
                        }
                        if button("Close").show(ui).clicked() {
                            self.outer = false;
                        }
                    }
                    if modal("Inner", self.nested)
                        .show(ui, |ui| {
                            text("Nested text only").show(ui);
                        })
                        .dismissed()
                    {
                        self.nested = false;
                    }
                })
                .dismissed()
            {
                self.outer = false;
            }
        });
    }
}

#[test]
fn modal_blocks_tablet_pad_actions_but_cancels_held_controls() {
    use TabletPadControl::*;
    let mut tester = TreeTester::new(Demo::default());
    let send = |tester: &mut TreeTester<Demo>, control| {
        tester.source.dispatch(
            &mut tester.text,
            UiEvent::TabletPad(TabletPadEvent { device: 0, control }),
        );
    };
    let button = |pressed| Button { index: 0, pressed };
    let ring = |phase, degrees| Ring {
        index: 0,
        phase,
        degrees,
    };
    send(&mut tester, button(true));
    send(&mut tester, ring(GesturePhase::Started, Some(15.)));
    tester.frame();
    tester.click("Open");
    tester.frame();
    send(
        &mut tester,
        Button {
            index: 1,
            pressed: true,
        },
    );
    send(&mut tester, ring(GesturePhase::Changed, Some(20.)));
    send(
        &mut tester,
        Dial {
            index: 0,
            detents: 1.,
        },
    );
    send(&mut tester, button(false));
    send(&mut tester, ring(GesturePhase::Ended, None));
    send(&mut tester, Focus(false));
    assert_eq!(
        tester.view().pad_events,
        [
            button(true),
            ring(GesturePhase::Started, Some(15.)),
            ButtonCancelled { index: 0 },
            ring(GesturePhase::Cancelled, None),
            Focus(false),
        ],
    );
}

fn fixture() -> TreeTester<Demo> {
    TreeTester::with_viewport(Demo::default(), Size::new(600., 500.))
}

fn point<V: TreeView>(ui: &TreeTester<V>, label: &str) -> (f32, f32) {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
    ((left + right) * 0.5, (top + bottom) * 0.5)
}

fn click_open(ui: &mut TreeTester<Demo>) -> u64 {
    let opener = ui.find("Open").unwrap().id;
    let (x, y) = point(ui, "Open");
    ui.click_point(x, y);
    assert!(ui.view().outer);
    opener
}

fn dispatch<V: TreeView>(ui: &mut TreeTester<V>, event: UiEvent) {
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
}

#[test]
fn modal_escapes_the_scroll_clip_traps_focus_and_restores_both_openers() {
    let mut ui = fixture();
    let opener = click_open(&mut ui);
    let outer = ui.find("Outer").unwrap();
    assert_eq!(ui.semantics().modal_root, Some(outer.id));
    assert!(outer.bounds[2] > 150. && outer.bounds[1] > 88.);
    assert_eq!(
        ui.semantics().focus,
        Some(ui.find("Project name").unwrap().id)
    );
    for _ in 0..6 {
        ui.press_key("Tab");
        assert_ne!(ui.semantics().focus, Some(opener));
    }

    let open_nested = ui.find("Open nested").unwrap().id;
    let (x, y) = point(&ui, "Open nested");
    ui.click_point(x, y);
    assert_eq!(
        ui.semantics().modal_root,
        Some(ui.find("Inner").unwrap().id)
    );
    assert_eq!(ui.semantics().focus, None);
    ui.advance(Duration::from_millis(150));
    ui.press_key("Escape");
    assert!(ui.view().outer && !ui.view().nested);
    assert_eq!(ui.semantics().focus, Some(open_nested));
    assert!(ui.frame_pending());
    let shows = ui.view().shows;
    ui.advance(Duration::from_millis(50));
    assert_eq!(ui.view().shows, shows);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.press_key("Escape");
    ui.advance(Duration::from_millis(150));
    assert_eq!(ui.semantics().modal_root, None);
    assert_eq!(ui.semantics().focus, Some(opener));
}

#[test]
fn backdrop_releases_only_a_completed_press_and_never_clicks_through() {
    let mut ui = fixture();
    let background = point(&ui, "Background");
    click_open(&mut ui);
    for phase in [PointerPhase::Down, PointerPhase::Cancel, PointerPhase::Up] {
        dispatch(
            &mut ui,
            UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x: f64::from(background.0),
                    y: f64::from(background.1),
                },
                button: Some(PointerButton::Primary),
                buttons: u32::from(phase == PointerPhase::Down),
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            }),
        );
    }
    assert!(ui.view().outer);
    ui.click_point(background.0, background.1);
    assert!(!ui.view().outer);
    assert_eq!(ui.view().background, 0);
    ui.advance(Duration::from_millis(150));
    click_open(&mut ui);
    ui.click("Close");
    assert!(!ui.view().outer);
}

#[test]
fn ime_gets_escape_first_and_locked_modal_rejects_both_dismiss_actions() {
    let mut ui = fixture();
    click_open(&mut ui);
    dispatch(
        &mut ui,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "合成".into(),
            cursor: None,
        }),
    );
    assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_some());
    ui.press_key("Escape");
    assert!(ui.view().outer);
    assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_none());
    ui.source.update(|view| view.locked = true);
    ui.frame();
    ui.press_key("Escape");
    ui.click_point(5., 5.);
    assert!(ui.view().outer);
    ui.click("Close");
    assert!(!ui.view().outer);
}

#[test]
fn empty_modal_clears_background_focus_and_blocks_text_input() {
    let mut ui = fixture();
    ui.source.update(|view| view.empty = true);
    ui.frame();
    let opener = click_open(&mut ui);
    assert_eq!(ui.semantics().focus, None);
    dispatch(&mut ui, UiEvent::TextInput("blocked".into()));
    ui.press_key("Tab");
    assert_eq!(ui.semantics().focus, None);
    assert_eq!(ui.view().name, "");
    ui.source.update(|view| view.empty = false);
    ui.frame();
    ui.focus_input("Project name");
    let input = ui.find("Project name").unwrap().id;
    ui.source.update(|view| view.nested = true);
    ui.frame();
    assert_eq!(ui.semantics().focus, None);
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(input));
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(opener));
}

#[test]
fn viewport_constrains_modal_and_wheels_scroll_its_body_only() {
    struct Tall;
    impl TreeView for Tall {
        fn show(&mut self, ui: &mut Ui<'_>) {
            scroll().width(120.).height(100.).show(ui, |ui| {
                box_().height(600.).show(ui);
                modal("Long settings", true)
                    .motion(Motion::None)
                    .show(ui, |ui| {
                        for index in 0..30 {
                            button(format!("Setting {index}"))
                                .key(index)
                                .height(30.)
                                .show(ui);
                        }
                    });
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Tall, Size::new(320., 240.));
    let dialog = ui
        .semantics()
        .node_by_role(SemanticRole::Dialog, "Long settings", None)
        .unwrap()
        .bounds;
    assert!(dialog[0] >= 16. && dialog[1] >= 16. && dialog[2] <= 304. && dialog[3] <= 224.);
    let wheel = |x, y| {
        UiEvent::Wheel(WheelEvent {
            position: Point { x, y },
            delta_x: 0.,
            delta_y: 70.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        })
    };
    dispatch(&mut ui, wheel(5., 5.));
    assert!(
        ui.scroll_offsets(ScrollAxis::Vertical)
            .iter()
            .all(|&offset| offset == 0.)
    );
    dispatch(&mut ui, wheel(160., 120.));
    assert_eq!(
        ui.scroll_offsets(ScrollAxis::Vertical)
            .iter()
            .filter(|&&offset| offset > 0.)
            .count(),
        1
    );

    // Even a delta larger than the remaining body range stops at the portal.
    let mut overshoot = wheel(160., 120.);
    if let UiEvent::Wheel(event) = &mut overshoot {
        event.delta_y = 10_000.;
    }
    dispatch(&mut ui, overshoot);
    let ports = ui.scroll_viewports(ScrollAxis::Vertical);
    assert_eq!(ports.len(), 2);
    assert_eq!(ports[0].1, 0.);
    assert!(ports[1].2 > 0.);
    assert_eq!(ports[1].1, ports[1].2);
}
