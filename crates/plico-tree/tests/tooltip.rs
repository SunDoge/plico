use plico_tree::testing::prelude::*;

use plico::Motion;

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
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().padding(20.).align(Align::Start).show(ui, |ui| {
            button("Behind").size(180., 36.).on_click(|| self.clicks += 1).show(ui);
            if !self.removed {
                button("First").size(180., 36.).tooltip(FIRST).disabled(self.disabled).show(ui);
            }
            column().tooltip("Outer description").child(button("Second").tooltip(SECOND)).show(ui);
            let (input, _) = text_input("Name", &mut self.name).show_id(ui);
            ui.tooltip(input, "Type a project name");
            if modal("Dialog", self.dialog).motion(Motion::None).show(ui, |ui| {
                button("Inside").tooltip("Inside dialog description").show(ui);
            }).dismissed()
            {
                self.dialog = false;
            }
        });
    }
}

fn tester(view: Demo) -> TreeTester<Demo> {
    TreeTester::with_viewport(view, (500., 350.))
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
    let event = UiEvent::mouse(
        phase,
        Point::new(f64::from(x0 + x1) / 2., f64::from(y0 + y1) / 2.),
        None,
        0,
        Modifiers::empty(),
    );
    ui.dispatch_event(event);
}

fn hover<V: TreeView>(ui: &mut TreeTester<V>, name: &str) {
    let bounds = ui.expect(name).bounds;
    move_pointer(ui, PointerPhase::Move, bounds);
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
    let tip = snapshot.expect_node(SemanticRole::Tooltip, FIRST);
    assert_eq!(tip.bounds, [0.; 4]);
    let anchor = ui.expect("First");
    assert_eq!(anchor.described_by, vec![tip.id]);
    ui.focus(anchor.id);
    assert!(visible(&ui, FIRST));
    assert_eq!(ui.expect("First").described_by, vec![tip.id]);
    ui.press_key("Escape");
    ui.assert_focused(anchor.id);
    ui.advance(Duration::from_secs(2));
    assert!(!visible(&ui, FIRST));
    ui.press_key("Tab");
    ui.focus(anchor.id);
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
    let behind = ui.expect("Behind").bounds;
    assert!(y0 >= behind[1] && y1 <= behind[3]);
    ui.click_point((x0 + x1) / 2., (y0 + y1) / 2.);
    assert_eq!(ui.view().clicks, 1);
    ui.update(|view| view.disabled = true);
    hover(&mut ui, "First");
    ui.advance(Duration::from_secs(1));
    assert!(visible(&ui, FIRST));
    ui.update(|view| view.removed = true);
    assert!(tip_bounds(&ui, FIRST).is_none());
    assert!(ui.source.animation_deadline().is_none());
}

#[test]
fn escape_hides_the_tip_inside_a_modal_before_closing_it() {
    let mut ui = tester(Demo {
        dialog: true,
        ..Default::default()
    });
    let id = ui.expect("Inside").id;
    ui.focus(id);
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
    let id = ui.expect("Name").id;
    ui.focus(id);
    assert!(visible(&ui, "Type a project name"));
    ui.dispatch_event(UiEvent::ime_preedit("合成", None));
    assert!(ui.ime_input().marked_range_utf16.is_some());
    ui.press_key("Escape");
    assert!(ui.ime_input().marked_range_utf16.is_none());
    assert!(visible(&ui, "Type a project name"));
    ui.dispatch_event(UiEvent::Focus(false));
    assert!(!visible(&ui, "Type a project name"));
}

#[test]
fn long_description_wraps_and_reanchors_above_the_button_on_resize() {
    const LONG: &str = "A longer description that wraps and stays within the window when the focused control is near its edge.";
    #[rustfmt::skip]
    fn wrapped_tooltip(ui: &mut Ui<'_>) {
        column().size_full().padding(8.).align(Align::End).justify(Justify::End).child(button("Edge").tooltip(LONG))
            .show(ui);
    }

    let mut ui = TreeTester::render((220., 180.), wrapped_tooltip);
    let target = ui.expect("Edge").id;
    ui.focus(target);
    let mut heights = Vec::new();
    for (w, h) in [(220, 180), (400, 240)] {
        ui.resize(w, h);
        let [l, t, r, b] = tip_bounds(&ui, LONG).unwrap();
        assert!(l >= 0. && t >= 0. && r <= w as f32 && b <= h as f32);
        assert!(b < ui.expect("Edge").bounds[1]);
        ui.assert_focused(target);
        heights.push(b - t);
    }
    assert!(heights[0] > heights[1]);
}

#[test]
fn anonymous_layout_preserves_the_order_and_parent_of_described_children() {
    let ui = tester(Demo::default());
    let snapshot = ui.semantics();
    let tip = snapshot.expect_node(SemanticRole::Tooltip, "Outer description");
    let outer = snapshot
        .nodes
        .iter()
        .find(|n| n.described_by.contains(&tip.id))
        .unwrap();
    assert_eq!(outer.role, SemanticRole::Generic);
    assert_eq!(outer.children, [ui.expect("Second").id, tip.id]);
    assert_eq!(
        &snapshot.root_children[..3],
        &[ui.expect("Behind").id, ui.expect("First").id, outer.id]
    );
}
