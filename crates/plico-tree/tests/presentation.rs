use plico_renderer::{PaintCommand, SemanticRole};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Presented {
    moved: bool,
    clicks: u32,
}

impl TreeView for Presented {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            let (x, scale) = if self.moved { (40., 1.5) } else { (0., 1.) };
            row()
                .absolute(50., 60.)
                .width(120.)
                .height(60.)
                .translate(x, 0.)
                .scale(scale)
                .group("Card")
                .show(ui, |ui| {
                    if button("Target")
                        .width_full()
                        .height_full()
                        .show(ui)
                        .clicked()
                    {
                        self.clicks += 1;
                    }
                });
        });
    }
}

#[test]
fn presentation_reuses_local_scene_and_moves_semantics_and_pointer_hits() {
    let mut ui = TreeTester::new(Presented::default());
    let before = ui.semantics();
    let card = before
        .node_by_role(SemanticRole::Group, "Card", None)
        .unwrap();
    let id = card.id;
    assert_eq!(card.bounds, [50., 60., 170., 120.]);

    ui.source.update(|view| view.moved = true);
    ui.frame();
    let snapshot = ui.semantics();
    let card = snapshot
        .node_by_role(SemanticRole::Group, "Card", None)
        .unwrap();
    assert_eq!(card.id, id);
    assert_eq!(card.bounds, [60., 45., 240., 135.]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 2);
    let scaled = ui.scene.flattened().commands.into_iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, .. }
            if transform.as_coeffs()[0] == 1.5 && transform.as_coeffs()[4] == 60.)
    });
    assert!(
        scaled,
        "scaled scene should land at the same left edge as the semantics"
    );
    ui.click_point(230., 110.);
    assert_eq!(ui.view().clicks, 1);
    ui.click_point(55., 85.);
    assert_eq!(ui.view().clicks, 1);
}
