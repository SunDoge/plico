use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};

struct ProfileForm {
    address_label: &'static str,
    name: String,
    address: String,
}

impl TreeView for ProfileForm {
    fn show(&mut self, ui: &mut Ui<'_>) {
        form().show(ui, |ui| {
            field("Name").description("For receipts.").show(ui, |ui| {
                text_input("", &mut self.name).width(200.).show(ui);
            });
            field(self.address_label).show(ui, |ui| {
                text_input("", &mut self.address).width(200.).show(ui);
            });
        });
    }
}

#[test]
fn fields_align_on_relayout_and_the_label_focuses_its_control() {
    let mut tester = TreeTester::new(ProfileForm {
        address_label: "Address",
        name: String::new(),
        address: String::new(),
    });
    let snapshot = tester.semantics();
    let first = snapshot
        .node_by_role(SemanticRole::TextInput, "Name", None)
        .unwrap();
    let group = snapshot
        .node_by_role(SemanticRole::Group, "Name", None)
        .unwrap();
    let second = snapshot
        .node_by_role(SemanticRole::TextInput, "Address", None)
        .unwrap();
    assert_eq!(first.bounds[0], second.bounds[0]);
    assert_eq!(group.controls, [first.id]);
    assert_eq!(
        first
            .relations
            .as_ref()
            .and_then(|r| r.description.as_deref()),
        Some("For receipts.")
    );
    tester.click_point(
        group.bounds[0] + 2.,
        (first.bounds[1] + first.bounds[3]) / 2.,
    );
    assert_eq!(tester.semantics().focus, Some(first.id));
    tester
        .source
        .update(|view| view.address_label = "Delivery address");
    tester.frame();
    let updated = tester.semantics();
    let name = updated
        .node_by_role(SemanticRole::TextInput, "Name", None)
        .unwrap();
    let address = updated
        .node_by_role(SemanticRole::TextInput, "Delivery address", None)
        .unwrap();
    assert_eq!(name.bounds[0], address.bounds[0]);
    assert!(name.bounds[0] > first.bounds[0]);
    assert_eq!(updated.focus, Some(first.id));
}
