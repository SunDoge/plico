//! Inspect system permissions and open their native settings.
//! @family Platform

use plico_tree::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
use plico_permissionflow::{
    Cancellation, Error, GuideOptions, Permission, Status, check, guide_with, request_with_cancel,
    ui::{Action, PermissionRow},
};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
type Checked = (Permission, Result<Status, Error>);

#[cfg(not(target_arch = "wasm32"))]
enum Message {
    Refresh(Vec<Checked>),
    Action(Checked),
}

#[cfg(not(target_arch = "wasm32"))]
struct SystemState {
    rows: Vec<PermissionRow>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    cancel: Cancellation,
    refreshing: bool,
    next_refresh: Option<Duration>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SystemState {
    fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            rows: Vec::new(),
            sender,
            receiver,
            cancel: Cancellation::default(),
            refreshing: false,
            next_refresh: cfg!(any(
                target_os = "ios",
                target_os = "android",
                target_os = "macos",
                windows
            ))
            .then_some(Duration::ZERO),
        }
    }

    fn refresh(&mut self) {
        self.refreshing = true;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let permissions = if cfg!(any(target_os = "ios", target_os = "android")) {
                &Permission::MOBILE[..]
            } else {
                &Permission::DESKTOP[..]
            };
            let rows = permissions
                .iter()
                .copied()
                .filter_map(|p| match check(p) {
                    Err(Error::Unsupported) => None,
                    value => Some((p, value)),
                })
                .collect();
            let _ = sender.send(Message::Refresh(rows));
        });
    }

    fn send(&mut self, action: Action) {
        let p = match action {
            Action::Request(p) | Action::Guide(p) => p,
        };
        if let Some(row) = self.rows.iter_mut().find(|r| r.permission == p) {
            row.busy = true;
        }
        let cancel = self.cancel.clone();
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = match action {
                Action::Request(_) => request_with_cancel(p, &cancel),
                Action::Guide(_) => guide_with(
                    p,
                    &cancel.with_timeout(Duration::from_secs(600)),
                    &GuideOptions::default(),
                ),
            };
            let _ = sender.send(Message::Action((p, result)));
        });
    }

    fn apply(&mut self, p: Permission, result: Result<Status, Error>, done: bool) {
        if let Some(row) = self.rows.iter_mut().find(|r| r.permission == p) {
            if let Ok(status) = &result {
                row.status = *status;
            }
            row.error = result.err().map(|e| e.to_string());
            if done {
                row.busy = false;
            }
        } else {
            self.rows.push(PermissionRow {
                permission: p,
                status: result.as_ref().copied().unwrap_or(Status::Unknown),
                error: result.err().map(|e| e.to_string()),
                busy: false,
            });
        }
    }

    fn receive(&mut self, now: Duration) {
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Refresh(batch) => {
                    self.refreshing = false;
                    self.next_refresh = (!batch.is_empty()).then(|| now + Duration::from_secs(1));
                    for (p, s) in batch {
                        self.apply(p, s, false);
                    }
                }
                Message::Action((p, result)) => {
                    self.apply(
                        p,
                        match result {
                            Err(Error::TimedOut { status }) => Ok(status),
                            value => value,
                        },
                        true,
                    );
                    self.next_refresh = Some(now);
                }
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SystemState {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    #[cfg(target_arch = "wasm32")]
    {
        text("System permissions are available in the desktop Gallery.").show(ui);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let now = ui.now();
        ui.local(SystemState::new, |system, ui| {
            system.receive(now);
            if !system.refreshing
                && let Some(next) = system.next_refresh
            {
                if now >= next {
                    system.refresh();
                } else {
                    ui.request_rebuild_at(next);
                }
            }
            if system.refreshing && system.rows.is_empty() {
                text("Checking permissions…").show(ui);
                return;
            }
            let mut action = None;
            column().size_full().gap(8.).show(ui, |ui| {
                column().padding(16.).gap(4.).show(ui, |ui| {
                    text("Permissions").font_size(20.).weight(700).show(ui);
                    text("Request asks for access. Guide opens the system settings for that permission.")
                        .color(Color::Muted).show(ui);
                });
                if system.rows.is_empty() {
                    column().grow(1.).justify(Justify::Center).align(Align::Center).show(ui, |ui| {
                        text("This system keeps none of these permissions for apps.").color(Color::Muted).show(ui);
                    });
                } else {
                    scroll().grow(1.).min_height(0.).show(ui, |ui| {
                        column().padding(16.).gap(8.).show(ui, |ui| {
                            for item in &system.rows {
                                let p = item.permission;
                                ui.keyed(p.id(), |ui| {
                                    let title = p.title_in("en");
                                    let disabled = item.busy || item.status == Status::Granted;
                                    row().gap(12.).padding(10.).align(Align::Center).radius(8.)
                                        .background(Color::Surface).border(1., Color::Border).show(ui, |ui| {
                                            column().min_width(0.).grow(1.).gap(2.).show(ui, |ui| {
                                                text(title).weight(700).show(ui);
                                                let status = item.error.as_deref().unwrap_or(item.status.label());
                                                let color = if item.error.is_some() {
                                                    Color::Danger
                                                } else if item.status == Status::Granted {
                                                    Color::Success
                                                } else {
                                                    Color::Muted
                                                };
                                                text(status).font_size(12.).color(color).show(ui);
                                            });
                                            if button("Request").aria_label(format!("Request {title}"))
                                                .disabled(disabled).show(ui).clicked()
                                            {
                                                action = Some(Action::Request(p));
                                            }
                                            if button("Guide").primary().aria_label(format!("Guide to {title}"))
                                                .disabled(disabled).show(ui).clicked()
                                            {
                                                action = Some(Action::Guide(p));
                                            }
                                        });
                                });
                            }
                        });
                    });
                }
            });
            if let Some(action) = action {
                system.send(action);
                ui.request_rebuild();
            }
        });
    }
}
