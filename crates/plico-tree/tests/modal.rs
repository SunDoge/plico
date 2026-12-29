use plico_tree::testing::prelude::*;

use plico::Motion;
use plico_renderer::{GesturePhase, TabletPadControl, TabletPadEvent};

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

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        scroll().size(150., 88.).padding(8.).show(ui, |ui| {
            button("Open").on_click(|| self.outer = true).show(ui);
            button("Background").on_click(|| self.background += 1).show(ui);
            if modal("Outer", self.outer).dismiss_on_backdrop(!self.locked)
                .dismiss_on_escape(!self.locked).show(ui, |ui| {
                    if self.empty {
                        text("Only text").show(ui);
                    } else {
                        text_input("Project name", &mut self.name).show(ui);
                        button("Open nested").on_click(|| self.nested = true).show(ui);
                        button("Close").on_click(|| self.outer = false).show(ui);
                    }
                    if modal("Inner", self.nested).child(text("Nested text only")).show(ui).dismissed() {
                        self.nested = false;
                    }
                }).dismissed()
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
        tester.dispatch_without_frame(UiEvent::TabletPad(TabletPadEvent { device: 0, control }));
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
    TreeTester::with_viewport(Demo::default(), (600., 500.))
}

fn point<V: TreeView>(ui: &TreeTester<V>, label: &str) -> (f32, f32) {
    let [left, top, right, bottom] = ui.expect(label).bounds;
    ((left + right) * 0.5, (top + bottom) * 0.5)
}

fn click_open(ui: &mut TreeTester<Demo>) -> u64 {
    let opener = ui.expect("Open").id;
    let (x, y) = point(ui, "Open");
    ui.click_point(x, y);
    assert!(ui.view().outer);
    opener
}

#[test]
fn modal_escapes_the_scroll_clip_traps_focus_and_restores_both_openers() {
    let mut ui = fixture();
    let opener = click_open(&mut ui);
    let outer = ui.expect("Outer");
    assert_eq!(ui.semantics().modal_root, Some(outer.id));
    assert!(outer.bounds[2] > 150. && outer.bounds[1] > 88.);
    ui.assert_focused(ui.expect("Project name").id);
    for _ in 0..6 {
        ui.press_key("Tab");
        assert_ne!(ui.semantics().focus, Some(opener));
    }

    let open_nested = ui.expect("Open nested").id;
    let (x, y) = point(&ui, "Open nested");
    ui.click_point(x, y);
    assert_eq!(ui.semantics().modal_root, Some(ui.expect("Inner").id));
    assert_eq!(ui.semantics().focus, None);
    ui.advance(Duration::from_millis(150));
    ui.press_key("Escape");
    assert!(ui.view().outer && !ui.view().nested);
    ui.assert_focused(open_nested);
    assert!(ui.frame_pending());
    let shows = ui.view().shows;
    ui.advance(Duration::from_millis(50));
    assert_eq!(ui.view().shows, shows);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.press_key("Escape");
    ui.advance(Duration::from_millis(150));
    assert_eq!(ui.semantics().modal_root, None);
    ui.assert_focused(opener);
}

#[test]
fn backdrop_releases_only_a_completed_press_and_never_clicks_through() {
    let mut ui = fixture();
    let background = point(&ui, "Background");
    click_open(&mut ui);
    for phase in [PointerPhase::Down, PointerPhase::Cancel, PointerPhase::Up] {
        ui.dispatch_event(PointerButton::Primary.at(
            phase,
            Point::new(f64::from(background.0), f64::from(background.1)),
        ));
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
    ui.dispatch_event(UiEvent::ime_preedit("合成", None));
    assert!(ui.ime_input().marked_range_utf16.is_some());
    ui.press_key("Escape");
    assert!(ui.view().outer);
    assert!(ui.ime_input().marked_range_utf16.is_none());
    ui.update(|view| view.locked = true);
    ui.press_key("Escape");
    ui.click_point(5., 5.);
    assert!(ui.view().outer);
    ui.click("Close");
    assert!(!ui.view().outer);
}

#[test]
fn empty_modal_clears_background_focus_and_blocks_text_input() {
    let mut ui = fixture();
    ui.update(|view| view.empty = true);
    let opener = click_open(&mut ui);
    assert_eq!(ui.semantics().focus, None);
    ui.dispatch_event(UiEvent::TextInput("blocked".into()));
    ui.press_key("Tab");
    assert_eq!(ui.semantics().focus, None);
    assert_eq!(ui.view().name, "");
    ui.update(|view| view.empty = false);
    ui.focus_input("Project name");
    let input = ui.expect("Project name").id;
    ui.update(|view| view.nested = true);
    assert_eq!(ui.semantics().focus, None);
    ui.press_key("Escape");
    ui.assert_focused(input);
    ui.press_key("Escape");
    ui.assert_focused(opener);
}

#[test]
fn viewport_constrains_modal_and_wheels_scroll_its_body_only() {
    let mut ui = TreeTester::render((320., 240.), |ui| {
        scroll().size(120., 100.).show(ui, |ui| {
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
    });
    let dialog = ui.node_bounds(SemanticRole::Dialog, "Long settings");
    assert!(dialog[0] >= 16. && dialog[1] >= 16. && dialog[2] <= 304. && dialog[3] <= 224.);
    let wheel = |x, y| UiEvent::scroll_pixels(Point { x, y }, [0., 70.]);
    ui.dispatch_event(wheel(5., 5.));
    assert!(
        ui.scroll_offsets(ScrollAxis::Vertical)
            .iter()
            .all(|&offset| offset == 0.)
    );
    ui.dispatch_event(wheel(160., 120.));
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
    ui.dispatch_event(overshoot);
    let ports = ui.scroll_viewports(ScrollAxis::Vertical);
    assert_eq!(ports.len(), 2);
    assert_eq!(ports[0].1, 0.);
    assert!(ports[1].2 > 0.);
    assert_eq!(ports[1].1, ports[1].2);
}

#[test]
fn modal_scrollport_reserves_the_focus_ring_inside_existing_padding() {
    #[rustfmt::skip]
    fn search_dialog(ui: &mut Ui<'_>) {
        modal("Search", true).width(320.).padding(16.).motion(Motion::None).show(ui, |ui| {
            text_input("Query", &mut String::new()).width_full().autofocus(true).show(ui);
        });
    }

    let ui = TreeTester::render((480., 300.), search_dialog);
    let [left, top, right, bottom] = ui
        .node_bounds(SemanticRole::TextInput, "Query")
        .map(f64::from);
    let (clip, _, range) = ui.scroll_viewports(ScrollAxis::Vertical)[0];
    assert_eq!(range, 0.);
    assert_eq!(right - left, 288.);
    assert!(clip.x0 <= left - 2. && clip.x1 >= right + 2., "{clip:?}");
    assert!(clip.y0 <= top - 2. && clip.y1 >= bottom + 2., "{clip:?}");
}
