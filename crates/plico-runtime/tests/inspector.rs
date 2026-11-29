use plico::{prelude::*, widgets::inspector};
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Inspected {
    open: bool,
    count: usize,
}

impl HostView for Inspected {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        inspector(cx, self.open, |cx| {
            if button(cx).text("Increment").clicked() {
                self.count += 1;
            }
            if self.count == 0 {
                text(cx, "Before");
            } else {
                text(cx, "After");
            }
        });
    }
}

#[test]
fn dock_inspects_the_same_content_across_toggles_and_updates_on_input() {
    let mut ui = Tester::new(Inspected::default(), 700, 350).unwrap();
    let id = ui
        .get_by_role(SemanticRole::Button, "Increment")
        .unwrap()
        .id;
    assert!(!ui.has_text("Elements"));
    ui.update_view(|view| view.open = true).unwrap();
    let row = ui
        .get_by_role(SemanticRole::TreeItem, "<Text>Before")
        .unwrap();
    let heading = ui.get_by_role(SemanticRole::Label, "Elements").unwrap();
    assert!((heading.bounds[1] - 8.).abs() <= 1., "{:?}", heading.bounds);
    assert!(row.bounds[0] >= 280., "{:?}", row.bounds);
    let tree = ui.get_by_role(SemanticRole::Tree, "Elements").unwrap();
    assert!((tree.bounds[0] - 288.).abs() <= 1., "{:?}", tree.bounds);
    ui.click("<Text>Before").unwrap();
    assert!(ui.has_text("Direction"));
    ui.click("Increment").unwrap();
    assert_eq!(ui.view().count, 1);
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>After")
            .is_ok()
    );
    assert!(
        ui.get_by_role(SemanticRole::TreeItem, "<Text>Before")
            .is_err()
    );
    ui.update_view(|view| view.open = false).unwrap();
    assert!(!ui.has_text("Elements"));
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Increment")
            .unwrap()
            .id,
        id
    );
}
