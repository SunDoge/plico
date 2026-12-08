use plico_editor::{
    DiffAnnotation, DiffDocument, DiffLayout, DiffSide, DiffState,
    retained_diff::diff_view_with_annotations,
};
use plico_renderer::SemanticRole;
use plico_tree::{Size, TreeTester, prelude::*};
use std::time::Duration;

struct Review {
    diff: DiffState,
}

impl TreeView for Review {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let notes = [
            DiffAnnotation {
                side: DiffSide::Old,
                line: 1,
                key: "hidden".into(),
            },
            DiffAnnotation {
                side: DiffSide::Old,
                line: 12,
                key: "change".into(),
            },
            DiffAnnotation {
                side: DiffSide::New,
                line: 12,
                key: "change".into(),
            },
            DiffAnnotation {
                side: DiffSide::New,
                line: 13,
                key: "common".into(),
            },
            DiffAnnotation {
                side: DiffSide::Old,
                line: 13,
                key: "common".into(),
            },
        ];
        diff_view_with_annotations(ui, &mut self.diff, 620., &notes, |ui, note| {
            let (height, label) = match (note.line, note.side) {
                (1, _) => (24., "Folded comment"),
                (12, DiffSide::Old) => (52., "Deleted line comment"),
                (12, DiffSide::New) => (25., "Added line comment"),
                (_, DiffSide::Old) => (24., "Original context comment"),
                (_, DiffSide::New) => (24., "New context comment"),
            };
            column().height(height).show(ui, |ui| {
                text(label).show(ui);
            });
        });
    }
}

fn fixture() -> TreeTester<Review> {
    let common: String = (0..12).map(|i| format!("common {i}\n")).collect();
    let diff = DiffState::new(DiffDocument::new(
        format!("{common}old value\nfinal line\n"),
        format!("{common}new value\nfinal line\n"),
    ));
    let mut ui = TreeTester::with_viewport(Review { diff }, Size::new(800., 640.));
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    ui
}

fn bounds(ui: &TreeTester<Review>, label: &str, occurrence: Option<usize>) -> [f32; 4] {
    ui.semantics()
        .node_by_role(SemanticRole::Label, label, occurrence)
        .unwrap()
        .bounds
}

#[test]
fn split_annotations_align_the_following_line_and_follow_context_expansion() {
    let mut ui = fixture();
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Label, "Folded comment", None)
            .is_none()
    );
    let old = bounds(&ui, "Deleted line comment", None);
    let new = bounds(&ui, "Added line comment", None);
    assert_eq!(old[1], new[1]);
    assert!(old[0] < new[0]);
    let old_final = bounds(&ui, "final line", Some(0));
    let new_final = bounds(&ui, "final line", Some(1));
    assert_eq!(old_final[1], new_final[1]);
    assert!(old_final[1] - old[1] >= 52.);
    ui.click("9 unchanged lines");
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    let folded = bounds(&ui, "Folded comment", None);
    assert!(folded[1] < bounds(&ui, "Deleted line comment", None)[1]);
}

#[test]
fn unified_annotations_follow_deleted_added_and_shared_lines() {
    let mut ui = fixture();
    ui.source
        .update(|view| view.diff.layout = DiffLayout::Unified);
    ui.frame();
    assert!(ui.settle_for(60, Duration::from_millis(16)));
    let removed = bounds(&ui, "Deleted line comment", None);
    let added = bounds(&ui, "Added line comment", None);
    assert!(bounds(&ui, "old value", None)[3] <= removed[1]);
    assert!(removed[3] <= bounds(&ui, "new value", None)[1]);
    assert!(bounds(&ui, "new value", None)[3] <= added[1]);
    let shared = bounds(&ui, "final line", None);
    let new = bounds(&ui, "New context comment", None);
    let old = bounds(&ui, "Original context comment", None);
    assert!(shared[3] <= new[1] && new[3] <= old[1]);
    assert_eq!(removed[0], added[0]);
}
