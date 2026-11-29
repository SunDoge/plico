use plico::prelude::*;
use plico::widgets::sidebar_entry;
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};
use std::time::Duration;

struct Mail {
    selected: &'static str,
    open: bool,
    edit: String,
}

impl HostView for Mail {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        button(cx).text("Before");
        let selected = self.selected;
        sidebar(cx)
            .aria_label("Mail")
            .width(220.)
            .height(155.)
            .children(|cx| {
                sidebar_section(cx, "Mailboxes", Some(&mut self.open), |cx| {
                    for label in ["Inbox", "Archive", "Activity"] {
                        cx.keyed(label, |cx| {
                            if sidebar_item(cx, label, selected == label, None).clicked() {
                                self.selected = label;
                            }
                        });
                    }
                    sidebar_entry(cx, "Unavailable account", false)
                        .disabled(true)
                        .children(|cx| {
                            text(cx, "Unavailable account");
                        });
                });
                sidebar_section(cx, "Labels", None, |cx| {
                    if sidebar_item(cx, "Invoices", selected == "Invoices", None).clicked() {
                        self.selected = "Invoices";
                    }
                });
            });
        button(cx).text("After");
        if self.selected == "Invoices" {
            plico::widgets::text_input_string(cx, "Invoice search", &mut self.edit)
                .autofocus(true)
                .response();
        }
    }
}

fn mail() -> Tester<Mail> {
    let mut ui = Tester::new(
        Mail {
            selected: "Inbox",
            open: true,
            edit: String::new(),
        },
        340,
        250,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

#[test]
fn sidebar_typeahead_cycles_across_matches_and_keeps_container_focus() {
    let mut ui = mail();
    let tree = ui.get_by_role(SemanticRole::Tree, "Mail").unwrap().id;
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    assert_eq!(ui.snapshot().focus, Some(tree));
    for (key, selected) in [("a", "Archive"), ("a", "Activity"), ("a", "Archive")] {
        ui.key(key).unwrap();
        assert_eq!(ui.view().selected, selected);
        assert_eq!(ui.snapshot().focus, Some(tree));
        let item = ui.get_by_role(SemanticRole::TreeItem, selected).unwrap();
        assert_eq!(
            ui.get_by_role(SemanticRole::Tree, "Mail")
                .unwrap()
                .active_descendant,
            Some(item.id)
        );
    }
    ui.advance(Duration::from_secs(2)).unwrap();
    ui.key("a").unwrap();
    assert_eq!(ui.view().selected, "Activity");
    ui.key("r").unwrap();
    assert_eq!(ui.view().selected, "Archive");
}

#[test]
fn keyboard_navigation_skips_headings_and_disabled_rows_and_reveals_selection() {
    let mut ui = mail();
    let tree = ui.get_by_role(SemanticRole::Tree, "Mail").unwrap();
    let last = ui.get_by_role(SemanticRole::TreeItem, "Invoices").unwrap();
    assert!(last.bounds[3] > tree.bounds[3]);
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    ui.key("End").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().selected, "Invoices");
    assert_eq!(ui.snapshot().focus, Some(tree.id));
    let end = ui.get_by_role(SemanticRole::TreeItem, "Invoices").unwrap();
    assert!(end.bounds[3] <= tree.bounds[3] + 1.);
    assert_eq!(end.states.tree_level, Some(2));
    assert_eq!(
        ui.get_by_role(SemanticRole::TreeItem, "Labels")
            .unwrap()
            .states
            .tree_level,
        Some(1)
    );
    ui.key("ArrowUp").unwrap();
    assert_eq!(ui.view().selected, "Activity");
    ui.key("Home").unwrap();
    assert_eq!(ui.view().selected, "Inbox");
    ui.key("Tab").unwrap();
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.get_by_role(SemanticRole::Button, "After").unwrap().id)
    );
}

#[test]
fn assistive_collapse_preserves_sidebar_focus_and_clears_an_unmounted_active_item() {
    let mut ui = mail();
    let tree_id = ui.get_by_role(SemanticRole::Tree, "Mail").unwrap().id;
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    for expanded in [false, false] {
        ui.execute(Command::SetExpanded {
            label: "Mailboxes".into(),
            expanded,
        })
        .unwrap();
        assert!(!ui.view().open);
        assert_eq!(ui.snapshot().focus, Some(tree_id));
        assert!(
            ui.get_by_role(SemanticRole::Tree, "Mail")
                .unwrap()
                .active_descendant
                .is_none()
        );
    }
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().selected, "Invoices");
    ui.execute(Command::SetExpanded {
        label: "Mailboxes".into(),
        expanded: true,
    })
    .unwrap();
    assert!(ui.view().open);
    assert_eq!(ui.snapshot().focus, Some(tree_id));
}
