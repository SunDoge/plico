//! The list and actions from MyGO examples/permissionflow. The host owns
//! requests and refreshes; the same view accepts deterministic test data.

use super::{Permission, Status};
use plico_tree::prelude::*;

pub struct PermissionRow {
    pub permission: Permission,
    pub status: Status,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Action {
    Request(Permission),
    Guide(Permission),
}

#[rustfmt::skip]
pub fn permission_list(ui: &mut Ui<'_>, rows: &[PermissionRow]) -> Option<Action> {
    let mut action = None;
    column().size_full().show(ui, |ui| {
        column().padding(16.).padding_bottom(8.).gap(4.).show(ui, |ui| {
            text("Permissions").font_size(20.).weight(700).show(ui);
            text(
                "Request asks for access. Guide opens the system settings for that permission.",
            ).color(Color::Muted).show(ui);
        });
        if rows.is_empty() {
            column().grow(1.).justify(Justify::Center).align(Align::Center).show(ui, |ui| {
                text("This system keeps none of these permissions for apps.").color(Color::Muted).show(ui);
            });
        } else {
            scroll().grow(1.).min_height(0.).show(ui, |ui| {
                column().width_full().padding_x(16.).padding_bottom(16.).gap(8.).show(ui, |ui| {
                    for item in rows {
                        let p = item.permission;
                        let title = p.title_in(ui.localizer().locale());
                        let radius = f32::from(ui.theme().metrics.radius);
                        let disabled = item.busy || item.status == Status::Granted;
                        row().key(p.id()).width_full().gap(12.).padding_x(12.).padding_y(10.).align(Align::Center)
                            .radius(radius).background(Color::Surface).border(1., Color::Border).show(ui, |ui| {
                                column().min_width(0.).grow(1.).gap(2.).show(ui, |ui| {
                                    text(title).weight(700).show(ui);
                                    let status =
                                        item.error.as_deref().unwrap_or(item.status.label());
                                    let color = if item.error.is_some() {
                                        Color::Danger
                                    } else if item.status == Status::Granted {
                                        Color::Success
                                    } else {
                                        Color::Muted
                                    };
                                    text(status).font_size(12.).color(color).show(ui);
                                });
                                if button("Request").aria_label(format!("Request {title}")).disabled(disabled)
                                    .show(ui).clicked()
                                {
                                    action = Some(Action::Request(p));
                                }
                                if button("Guide").primary().aria_label(format!("Guide to {title}"))
                                    .disabled(disabled).show(ui).clicked()
                                {
                                    action = Some(Action::Guide(p));
                                }
                            });
                    }
                });
            });
        }
    });
    action
}

#[cfg(not(target_arch = "wasm32"))]
mod system;
#[cfg(not(target_arch = "wasm32"))]
pub use system::system_permissions;
