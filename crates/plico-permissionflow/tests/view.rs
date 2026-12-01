#![cfg(feature = "ui")]

use plico::UiContext;
use plico_permissionflow::{
    Permission, Status,
    ui::{Action, PermissionRow, permission_list},
};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Example {
    rows: Vec<PermissionRow>,
    commands: Vec<Action>,
}

impl HostView for Example {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if let Some(action) = permission_list(cx, &self.rows) {
            let target = match action {
                Action::Request(p) | Action::Guide(p) => p,
            };
            self.rows
                .iter_mut()
                .find(|r| r.permission == target)
                .unwrap()
                .busy = true;
            self.commands.push(action);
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
    let mut ui = Tester::new(
        Example {
            rows: vec![granted, denied],
            ..Default::default()
        },
        520,
        640,
    )
    .unwrap();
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
    ui.click("Request Microphone").unwrap();
    assert_eq!(
        ui.view().commands,
        [Action::Request(Permission::Microphone)]
    );
    ui.frame().unwrap();
    assert!(ui.find("Guide to Microphone").unwrap().disabled);
    ui.update_view(|view| {
        view.rows[1].busy = false;
    })
    .unwrap();
    ui.click("Guide to Microphone").unwrap();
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
    let ui = Tester::new(Example::default(), 520, 640).unwrap();
    assert!(
        ui.find("This system keeps none of these permissions for apps.")
            .is_ok()
    );
    assert!(ui.find("Request").is_err());
}
