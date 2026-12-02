//! The list and actions from MyGO examples/permissionflow. The host owns
//! requests and refreshes; the same view accepts deterministic test data.

use super::{Permission, Status};
use plico::prelude::*;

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

#[component]
#[rustfmt::skip]
pub fn permission_list(cx: &mut UiContext, rows: &[PermissionRow]) -> Option<Action> {
    let mut action = None;
    column(cx).width_percent(100.).height_percent(100.).gap(8) + |cx| {
        column(cx).padding(16).gap(4) + |cx| {
            text(cx, "Permissions").font_size(20).weight(700);
            text(cx, "Request asks for access. Guide opens the system settings for that permission.")
                .color(Color::Muted);
        };
        if rows.is_empty() {
            column(cx).grow(1.).justify(Justify::Center).align(Align::Center) + |cx| {
                text(cx, "This system keeps none of these permissions for apps.").color(Color::Muted);
            };
        } else {
            column(cx).grow(1.).min_height(0.).scroll_y(true).padding(16).gap(8) + |cx| {
                for item in rows {
                    cx.keyed(item.permission.id(), |cx| {
                        let p = item.permission;
                        let title = p.title_in(cx.localizer().locale());
                        let disabled = item.busy || item.status == Status::Granted;
                        row(cx).gap(12).padding(10).align(Align::Center).radius(8.).background(Color::Surface)
                            .border(1., Color::Border) + |cx|
                        {
                            column(cx).min_width(0.).grow(1.).gap(2) + |cx| {
                                text(cx, title).weight(700);
                                let status = item.error.as_deref().unwrap_or(item.status.label());
                                let color = if item.error.is_some() {
                                    Color::Danger
                                } else if item.status == Status::Granted {
                                    Color::Success
                                } else {
                                    Color::Muted
                                };
                                text(cx, status).font_size(12).color(color);
                            };
                            if button(cx).text("Request").aria_label(format!("Request {}", title))
                                .disabled(disabled).clicked()
                            {
                                action = Some(Action::Request(p));
                            }
                            if button(cx).text("Guide").primary().aria_label(format!("Guide to {}", title))
                                .disabled(disabled).clicked()
                            {
                                action = Some(Action::Guide(p));
                            }
                        };
                    });
                }
            };
        }
    };
    action
}

#[cfg(not(target_arch = "wasm32"))]
mod system;
#[cfg(not(target_arch = "wasm32"))]
pub use system::system_permissions;
