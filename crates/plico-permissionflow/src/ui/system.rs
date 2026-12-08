use super::{Action, Permission, PermissionRow, Status, permission_list};
use crate::{Cancellation, Error, check, guide_with, request_with_cancel};
use plico_tree::{RebuildHandle, Ui, widgets::text};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

type Checked = (Permission, Result<Status, Error>);
enum Message {
    Refresh(Vec<Checked>),
    Action(Checked),
}

struct System {
    rows: Vec<PermissionRow>,
    wake: RebuildHandle,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    cancel: Cancellation,
    refreshing: bool,
    next_refresh: Option<Duration>,
}

impl System {
    fn new(wake: RebuildHandle) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            rows: Vec::new(),
            wake,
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
        let wake = self.wake.clone();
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
            if sender.send(Message::Refresh(rows)).is_ok() {
                wake.request();
            }
        });
    }
    fn send(&mut self, action: Action, locale: String) {
        let p = match action {
            Action::Request(p) | Action::Guide(p) => p,
        };
        if let Some(row) = self.rows.iter_mut().find(|r| r.permission == p) {
            row.busy = true;
        }
        let cancel = self.cancel.clone();
        let sender = self.sender.clone();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let result = match action {
                Action::Request(_) => request_with_cancel(p, &cancel),
                Action::Guide(_) => guide_with(
                    p,
                    &cancel.with_timeout(Duration::from_secs(600)),
                    &crate::GuideOptions {
                        locale: Some(locale),
                        ..Default::default()
                    },
                ),
            };
            if sender.send(Message::Action((p, result))).is_ok() {
                wake.request();
            }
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
impl Drop for System {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Mount the permission list for the current system. Checks run off the UI
/// thread and pending guides stop when their owning view unmounts.

pub fn system_permissions(ui: &mut Ui<'_>) {
    ui.local_async(System::new, |system, ui| {
        let now = ui.now();
        system.receive(now);
        if !ui.window_occluded()
            && !system.refreshing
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
        if let Some(action) = permission_list(ui, &system.rows) {
            system.send(action, ui.localizer().locale().to_owned());
            ui.request_rebuild();
        }
    });
}
