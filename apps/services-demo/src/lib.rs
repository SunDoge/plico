//! UI + value protocol only. The worker is compiled into main.rs, never this module.
pub mod icons;
use plico_app_host::TreeServiceApp;
use plico_tree::{fmt, prelude::*};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    #[default]
    Idle,
    Running,
    Completed,
    Cancelled,
    Failed,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSnapshot {
    pub instance: u64,
    pub task_id: u64,
    pub started: u64,
    pub completed: u64,
    pub progress: u8,
    pub status: TaskStatus,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskCommand {
    Start,
    Cancel,
}

/// Ordinary Rust UI state. The host owns the live worker and projects a
/// read-only snapshot into each declaration.
#[derive(Default, Serialize, Deserialize)]
pub struct Application {
    counter: u64,
    details: bool,
}

impl TreeServiceApp for Application {
    type Snapshot = TaskSnapshot;
    type Command = TaskCommand;

    fn show(
        &mut self,
        ui: &mut Ui<'_>,
        services: &mut plico_dev::services::Services<TaskSnapshot, TaskCommand>,
    ) {
        workspace(ui, services, &mut self.counter, &mut self.details);
    }
}

#[rustfmt::skip]
fn workspace(
    ui: &mut Ui<'_>,
    services: &mut plico_dev::services::Services<TaskSnapshot, TaskCommand>,
    counter: &mut u64,
    details: &mut bool,
) {
    scroll().size_full().show(ui, |ui| {
        column().width_full().padding(24.).gap(16.).show(ui, |ui| {
            row().width_full().align(Align::Center).gap(12.).show(ui, |ui| {
                icon(&crate::icons::LAYERS).size(26., 26.).color(Color::Accent).show(ui);
                column().width(0.).grow(1.).gap(5.).show(ui, |ui| {
                    text("Task workspace").font_size(24.).weight(750).show(ui);
                    text("Start or cancel a background task while using the interface.")
                        .color(Color::Muted).show(ui);
                });
            });
            {
                let task = services.snapshot().clone();
                let running = task.status == TaskStatus::Running;
                column().width_full().padding(16.).gap(12.).radius(10.).background(Color::Panel)
                    .border(1., Color::Border).show(ui, |ui| {
                    row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
                        text("Background task").font_size(16.).weight(650).show(ui);
                        text(match task.status {
                            TaskStatus::Idle => "Ready",
                            TaskStatus::Running => "Running",
                            TaskStatus::Completed => "Completed",
                            TaskStatus::Cancelled => "Cancelled",
                            TaskStatus::Failed => "Could not start",
                        }).color(Color::Muted).show(ui);
                    });
                    progress(ui, "Progress", f32::from(task.progress) / 100.);
                    row().width_full().gap(8.).wrap(true).show(ui, |ui| {
                        if button("Start task").primary().disabled(running).show(ui).clicked() {
                            services.send(TaskCommand::Start);
                        }
                        if button("Cancel task").disabled(!running).show(ui).clicked() {
                            services.send(TaskCommand::Cancel);
                        }
                    });
                    fmt!("Completed tasks: {}", task.completed).color(Color::Muted).show(ui);
                });
            }
            {
                column().width_full().padding(16.).gap(10.).radius(10.).background(Color::Panel)
                    .border(1., Color::Border).show(ui, |ui| {
                    text("View state").font_size(16.).weight(650).show(ui);
                    text("Local interface state stays independent of the background task.")
                        .font_size(13.).color(Color::Muted).show(ui);
                    row().gap(12.).align(Align::Center).show(ui, |ui| {
                        if button("Increment view counter").show(ui).clicked() {
                            *counter += 1;
                        }
                        fmt!("View counter: {}", *counter).font_size(18.).weight(650).show(ui);
                    });
                    state_details(ui, details);
                });
            }
            text("The task is simulated; no files or network requests are made.")
                .font_size(14.).color(Color::Muted).show(ui);
        });
    });
}

#[rustfmt::skip]
fn state_details(ui: &mut Ui<'_>, details: &mut bool) {
    checkbox("Show state details", details).show(ui);
    if *details {
        text("This counter belongs to the interface. Starting or cancelling a task does not reset it.")
            .color(Color::Muted).show(ui);
    }
}
