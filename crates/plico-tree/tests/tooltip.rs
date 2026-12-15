#[path = "../../../tests/support/pointer.rs"]
mod pointer;

use std::time::Duration;

use plico::Motion;
use plico_renderer::{
    FrameSource, ImeEvent, Modifiers, Point, PointerPhase, SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

const FIRST: &str = "First helpful description";
const SECOND: &str = "Second helpful description";

#[derive(Default)]
struct Demo {
    shows: usize,
    clicks: usize,
    disabled: bool,
    removed: bool,
    dialog: bool,
    name: String,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().padding(20.).align(Align::Start).show(ui, |ui| {
            if button("Behind").width(180.).height(36.).show(ui).clicked() {
                self.clicks += 1;
            }
            if !self.removed {
                button("First")
                    .width(180.)
                    .height(36.)
                    .tooltip(FIRST)
                    .disabled(self.disabled)
                    .show(ui);
            }
            column().tooltip("Outer description").show(ui, |ui| {
                button("Second").tooltip(SECOND).show(ui);
            });
            let (input, _) = text_input("Name", &mut self.name).show_id(ui);
            ui.tooltip(input, "Type a project name");
            if modal("Dialog", self.dialog)
                .motion(Motion::None)
                .show(ui, |ui| {
                    button("Inside")
                        .tooltip("Inside dialog description")
                        .show(ui);
                })
                .dismissed()
            {
                self.dialog = false;
            }
        });
    }
}

fn tester(view: Demo) -> TreeTester<Demo> {
    TreeTester::with_viewport(view, Size::new(500., 350.))
}

fn tip_bounds<V: TreeView>(ui: &TreeTester<V>, label: &str) -> Option<[f32; 4]> {
    ui.semantics()
        .node_by_role(SemanticRole::Tooltip, label, None)
        .map(|tip| tip.bounds)
}

fn visible<V: TreeView>(ui: &TreeTester<V>, label: &str) -> bool {
    tip_bounds(ui, label).is_some_and(|[l, t, r, b]| l < r && t < b)
}

fn move_pointer<V: TreeView>(
    ui: &mut TreeTester<V>,
    phase: PointerPhase,
    [x0, y0, x1, y1]: [f32; 4],
) {
    let event = pointer::event(
        phase,
        Point {
            x: f64::from(x0 + x1) / 2.,
            y: f64::from(y0 + y1) / 2.,
        },
        None,
        0,
        Modifiers::empty(),
    );
    ui.source.dispatch(&mut ui.text, event);
    ui.frame();
}

fn hover<V: TreeView>(ui: &mut TreeTester<V>, name: &str) {
    let bounds = ui.find(name).unwrap().bounds;
    move_pointer(ui, PointerPhase::Move, bounds);
}

fn focus<V: TreeView>(ui: &mut TreeTester<V>, id: u64) {
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: id })
    );
    ui.frame();
}

#[test]
fn hover_uses_the_injected_clock_and_waits_without_declaring_or_layout() {
    let mut ui = tester(Demo::default());
    ui.advance(Duration::from_secs(100));
    hover(&mut ui, "First");
    assert!(!visible(&ui, FIRST));
    assert!(ui.source.animation_deadline().is_some());
    let shows = ui.view().shows;
    ui.advance(Duration::from_millis(599));
    assert!(!visible(&ui, FIRST));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.view().shows, shows);
    assert!(!ui.frame_pending());
    ui.advance(Duration::from_millis(1));
    assert!(visible(&ui, FIRST));
    assert_eq!(ui.view().shows, shows);
    assert!(ui.source.animation_deadline().is_none());
    assert!(!ui.frame_pending());
}

#[test]
fn focus_exposes_a_stable_description_and_escape_suppresses_until_focus_leaves() {
    let mut ui = tester(Demo::default());
    let snapshot = ui.semantics();
    let tip = snapshot
        .node_by_role(SemanticRole::Tooltip, FIRST, None)
        .unwrap();
    assert_eq!(tip.bounds, [0.; 4]);
    let anchor = ui.find("First").unwrap();
    assert_eq!(anchor.described_by, vec![tip.id]);
    focus(&mut ui, anchor.id);
    assert!(visible(&ui, FIRST));
    assert_eq!(ui.find("First").unwrap().described_by, vec![tip.id]);
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(anchor.id));
    ui.advance(Duration::from_secs(2));
    assert!(!visible(&ui, FIRST));
    ui.press_key("Tab");
    focus(&mut ui, anchor.id);
    assert!(visible(&ui, FIRST));
}

#[test]
fn warm_hover_chooses_the_innermost_description_and_then_expires() {
    let mut ui = tester(Demo::default());
    hover(&mut ui, "First");
    ui.advance(Duration::from_millis(600));
    hover(&mut ui, "Second");
    assert!(visible(&ui, SECOND));
    assert!(!visible(&ui, "Outer description"));
    move_pointer(&mut ui, PointerPhase::Leave, [0.; 4]);
    ui.advance(Duration::from_millis(401));
    hover(&mut ui, "First");
    assert!(!visible(&ui, FIRST));
}

#[test]
fn a_disabled_anchor_keeps_its_tip_and_the_tooltip_passes_pointer_input_through() {
    let mut ui = tester(Demo::default());
    hover(&mut ui, "First");
    ui.advance(Duration::from_millis(600));
    let [x0, y0, x1, y1] = tip_bounds(&ui, FIRST).unwrap();
    let behind = ui.find("Behind").unwrap().bounds;
    assert!(y0 >= behind[1] && y1 <= behind[3]);
    ui.click_point((x0 + x1) / 2., (y0 + y1) / 2.);
    assert_eq!(ui.view().clicks, 1);
    ui.source.update(|view| view.disabled = true);
    ui.frame();
    hover(&mut ui, "First");
    ui.advance(Duration::from_secs(1));
    assert!(visible(&ui, FIRST));
    ui.source.update(|view| view.removed = true);
    ui.frame();
    assert!(tip_bounds(&ui, FIRST).is_none());
    assert!(ui.source.animation_deadline().is_none());
}

#[test]
fn escape_hides_the_tip_inside_a_modal_before_closing_it() {
    let mut ui = tester(Demo {
        dialog: true,
        ..Default::default()
    });
    let id = ui.find("Inside").unwrap().id;
    focus(&mut ui, id);
    assert!(visible(&ui, "Inside dialog description"));
    ui.press_key("Escape");
    assert!(!visible(&ui, "Inside dialog description"));
    assert!(ui.view().dialog);
    ui.press_key("Escape");
    assert!(!ui.view().dialog);
}

#[test]
fn escape_cancels_ime_before_the_tip_and_window_blur_dismisses_it() {
    let mut ui = tester(Demo::default());
    let id = ui.find("Name").unwrap().id;
    focus(&mut ui, id);
    assert!(visible(&ui, "Type a project name"));
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Ime(ImeEvent::Preedit {
            text: "合成".into(),
            cursor: None,
        }),
    );
    ui.frame();
    assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_some());
    ui.press_key("Escape");
    assert!(ui.source.ime_state().unwrap().marked_range_utf16.is_none());
    assert!(visible(&ui, "Type a project name"));
    ui.source.dispatch(&mut ui.text, UiEvent::Focus(false));
    ui.frame();
    assert!(!visible(&ui, "Type a project name"));
}

#[test]
fn long_description_wraps_and_reanchors_above_the_button_on_resize() {
    const LONG: &str = "A longer description that wraps and stays within the window when the focused control is near its edge.";
    struct Long;
    impl TreeView for Long {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size_full()
                .padding(8.)
                .align(Align::End)
                .justify(Justify::End)
                .show(ui, |ui| {
                    button("Edge").tooltip(LONG).show(ui);
                });
        }
    }
    let mut ui = TreeTester::with_viewport(Long, Size::new(220., 180.));
    let target = ui.find("Edge").unwrap().id;
    focus(&mut ui, target);
    let mut heights = Vec::new();
    for (w, h) in [(220, 180), (400, 240)] {
        ui.resize(w, h);
        let [l, t, r, b] = tip_bounds(&ui, LONG).unwrap();
        assert!(l >= 0. && t >= 0. && r <= w as f32 && b <= h as f32);
        assert!(b < ui.find("Edge").unwrap().bounds[1]);
        assert_eq!(ui.semantics().focus, Some(target));
        heights.push(b - t);
    }
    assert!(heights[0] > heights[1]);
}

#[test]
fn anonymous_layout_preserves_the_order_and_parent_of_described_children() {
    let ui = tester(Demo::default());
    let snapshot = ui.semantics();
    let tip = snapshot
        .node_by_role(SemanticRole::Tooltip, "Outer description", None)
        .unwrap();
    let outer = snapshot
        .nodes
        .iter()
        .find(|n| n.described_by.contains(&tip.id))
        .unwrap();
    assert_eq!(outer.role, SemanticRole::Generic);
    assert_eq!(outer.children, [ui.find("Second").unwrap().id, tip.id]);
    assert_eq!(
        &snapshot.root_children[..3],
        &[
            ui.find("Behind").unwrap().id,
            ui.find("First").unwrap().id,
            outer.id
        ]
    );
}
