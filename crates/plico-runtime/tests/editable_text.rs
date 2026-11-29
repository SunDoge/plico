use plico::prelude::*;
use plico_renderer::{ImeEvent, SemanticRole, UiEvent};
use plico_runtime::{HostView, testing::Tester};
use std::time::Duration;

struct Files {
    name: String,
    changes: usize,
    other_clicks: usize,
}

impl HostView for Files {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(10.).gap(10.).children(|cx| {
            if editable_text(cx, &mut self.name).changed() {
                self.changes += 1;
            }
            if button(cx).text("Other").clicked() {
                self.other_clicks += 1;
            }
        });
    }
}

fn files(name: &str) -> Tester<Files> {
    Tester::new(
        Files {
            name: name.into(),
            changes: 0,
            other_clicks: 0,
        },
        420,
        160,
    )
    .unwrap()
}

#[test]
fn double_click_edits_only_the_stem_and_tab_commits_without_stealing_focus() {
    let mut ui = files("表紙.snapshot.png");
    ui.click("表紙.snapshot.png").unwrap();
    assert!(!ui.has_text("Edit text"));
    ui.advance(Duration::from_millis(600)).unwrap();
    ui.click("表紙.snapshot.png").unwrap();
    assert!(!ui.has_text("Edit text"));
    ui.click("表紙.snapshot.png").unwrap();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Edit text")
        .unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    assert!(editor.bounds[3] - editor.bounds[1] >= 20.);

    ui.type_text("封面").unwrap();
    assert_eq!(ui.view().name, "表紙.snapshot.png");
    ui.key("Tab").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().name, "封面.png");
    assert_eq!(ui.view().changes, 1);
    let other = ui.find("Other").unwrap();
    assert_eq!(ui.snapshot().focus, Some(other.id));
    assert!(!ui.has_text("Edit text"));
}

#[test]
fn enter_and_escape_return_focus_and_report_only_a_committed_change() {
    let mut ui = files(".gitignore");
    ui.key("Tab").unwrap();
    ui.key("Space").unwrap();
    assert!(!ui.has_text("Edit text"));
    ui.key("Enter").unwrap();
    ui.type_text("discard").unwrap();
    ui.key("Escape").unwrap();
    ui.settle().unwrap();
    let label = ui.get_by_role(SemanticRole::Label, ".gitignore").unwrap();
    assert_eq!(ui.snapshot().focus, Some(label.id));
    assert_eq!(ui.view().changes, 0);

    ui.key("Enter").unwrap();
    ui.type_text("ignore").unwrap();
    ui.key("Enter").unwrap();
    ui.settle().unwrap();
    let label = ui.get_by_role(SemanticRole::Label, "ignore").unwrap();
    assert_eq!(ui.snapshot().focus, Some(label.id));
    assert_eq!(ui.view().name, "ignore");
    assert_eq!(ui.view().changes, 1);

    ui.key("Enter").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().changes, 1);
}

#[test]
fn escape_clears_preedit_before_cancelling_and_another_click_can_commit() {
    let mut ui = files("Notes.md");
    ui.key("Tab").unwrap();
    ui.key("Enter").unwrap();
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "计划".into(),
        cursor: None,
    }))
    .unwrap();
    ui.key("Escape").unwrap();
    assert!(ui.has_text("Edit text"));
    assert_eq!(ui.view().changes, 0);

    ui.type_text("Draft").unwrap();
    ui.click("Other").unwrap();
    assert_eq!(ui.view().name, "Draft.md");
    assert_eq!(ui.view().changes, 1);
    assert_eq!(ui.view().other_clicks, 1);
    let other = ui.find("Other").unwrap();
    assert_eq!(ui.snapshot().focus, Some(other.id));
}
