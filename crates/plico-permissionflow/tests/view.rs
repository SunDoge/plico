#![cfg(feature = "ui")]

use plico_permissionflow::{
    Permission, Status,
    ui::{Action, PermissionRow, permission_list},
};
use plico_tree::{Size, TreeTester, TreeView, Ui};

#[derive(Default)]
struct Example {
    rows: Vec<PermissionRow>,
    commands: Vec<Action>,
}

impl TreeView for Example {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if let Some(action) = permission_list(ui, &self.rows) {
            let target = match action {
                Action::Request(p) | Action::Guide(p) => p,
            };
            self.rows
                .iter_mut()
                .find(|r| r.permission == target)
                .unwrap()
                .busy = true;
            self.commands.push(action);
            ui.request_rebuild();
        }
    }
}

#[test]
fn granted_and_pending_actions_are_disabled_and_dispatch_names_are_scoped() {
    let granted = PermissionRow {
        permission: Permission::Accessibility,
        status: Status::Granted,
        error: None,
        busy: false,
    };
    let denied = PermissionRow {
        permission: Permission::Microphone,
        status: Status::Denied,
        error: None,
        busy: false,
    };
    let mut ui = TreeTester::with_viewport(
        Example {
            rows: vec![granted, denied],
            ..Default::default()
        },
        Size::new(520., 640.),
    );
    assert!(
        ui.find(&format!("Request {}", Permission::Accessibility.title()))
            .unwrap()
            .disabled
    );
    assert!(
        ui.find(&format!("Guide to {}", Permission::Accessibility.title()))
            .unwrap()
            .disabled
    );
    ui.click("Request Microphone");
    assert_eq!(
        ui.view().commands,
        [Action::Request(Permission::Microphone)]
    );
    ui.frame();
    assert!(ui.find("Guide to Microphone").unwrap().disabled);
    ui.source.update(|view| {
        view.rows[1].busy = false;
    });
    ui.frame();
    ui.click("Guide to Microphone");
    assert_eq!(
        ui.view().commands,
        [
            Action::Request(Permission::Microphone),
            Action::Guide(Permission::Microphone)
        ]
    );
}

#[test]
fn empty_system_names_the_reason_and_does_not_offer_controls() {
    let ui = TreeTester::with_viewport(Example::default(), Size::new(520., 640.));
    assert!(
        ui.find("This system keeps none of these permissions for apps.")
            .is_some()
    );
    assert!(ui.find("Request").is_none());
}
