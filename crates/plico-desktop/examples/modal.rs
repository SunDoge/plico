//! Static native input inside a modal. No serializable input/credential state.
use plico_desktop::WindowOptions;
use plico_tree::prelude::*;

#[derive(Default)]
struct Demo {
    open: bool,
    name: String,
    saved: String,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(32.).gap(20.).size_full().background(Color::Surface).show(ui, |ui| {
            text("Project settings").font_size(28.).weight(650).show(ui);
            text(if self.saved.is_empty() { "Give your project a name." } else { self.saved.as_str() })
                .color(Color::Muted).show(ui);
            if button("Rename project").primary().show(ui).clicked() {
                self.name.clone_from(&self.saved);
                self.open = true;
            }
            let dialog = modal("Rename project", self.open).show(ui, |ui| {
                text("Project name").font_size(12.).color(Color::Muted).show(ui);
                let input = text_input("Project name", &mut self.name).width_full().placeholder("A new project")
                    .autofocus(true).show(ui);
                row().gap(8.).justify(Justify::End).wrap(true).show(ui, |ui| {
                    if button("Cancel").ghost().show(ui).clicked() {
                        self.open = false;
                    }
                    let empty = self.name.is_empty();
                    let save = button("Save name").primary().disabled(empty).show(ui).clicked();
                    if !empty && (save || input.submitted()) {
                        self.saved.clone_from(&self.name);
                        self.open = false;
                    }
                });
            });
            if dialog.dismissed() {
                self.open = false;
            }
            if !self.open && dialog.inner.is_some() {
                ui.request_rebuild();
            }
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_tree_with_services(
        Demo::default(),
        WindowOptions::new().title("Plico · Modal"),
        plico_desktop::DesktopServices::interactive(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::SemanticRole;
    use plico_tree::TreeTester;

    #[test]
    fn commits_or_discards_the_draft_and_closes_without_another_input_event() {
        let mut tester = TreeTester::new(Demo::default());
        tester.click_button("Rename project");
        tester.type_text("Orbit");
        tester.press_key("Enter");
        assert!(tester.has_text("Orbit"));
        assert!(!tester.view().open);

        tester.click_button("Rename project");
        tester.type_text(" II");
        tester.click_button("Cancel");
        assert_eq!(tester.view().saved, "Orbit");

        tester.click_button("Rename project");
        tester.press_key("Escape");
        assert!(
            tester
                .semantics()
                .node_by_role(SemanticRole::TextInput, "Project name", None)
                .is_none()
        );
    }
}
