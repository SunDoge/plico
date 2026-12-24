use plico_tree::{Size, prelude::*};

use super::{Fixture, UI, mount};

#[derive(Debug)]
pub(super) struct Alert {
    open: bool,
    config: AlertConfig,
    actions: Vec<i32>,
}

impl Alert {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        if self.config.opener && button("Ask").show(ui).clicked() {
            self.open = true;
        }
        let buttons: Vec<_> = self
            .config
            .buttons
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let mut button = AlertButton::new(label);
                if self.config.destructive.contains(&(index as u32)) {
                    button = button.destructive();
                }
                button
            })
            .collect();
        let outcome = alert_dialog(
            ui,
            &mut self.open,
            &self.config.title,
            &self.config.message,
            &buttons,
        );
        if let Some(outcome) = outcome {
            self.actions.push(match outcome {
                AlertChoice::Action(index) => i32::try_from(index).unwrap_or(i32::MAX),
                AlertChoice::Dismissed => -2,
            });
        }
    }
}

#[derive(Debug, tyle::Tyle)]
pub struct AlertConfig {
    pub title: String,
    pub message: String,
    pub buttons: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub opener: bool,
    pub destructive: Vec<u32>,
}

#[tyle::export]
pub fn mount_alert(config: AlertConfig) {
    assert!(config.width > 0 && config.height > 0);
    let size = Size::new(config.width as f32, config.height as f32);
    let open = !config.opener;
    let view = Fixture::Alert(Alert {
        open,
        config,
        actions: Vec::new(),
    });
    mount(view, size)
}

#[derive(tyle::Tyle)]
pub struct AlertState {
    pub open: bool,
    pub actions: Vec<i32>,
}

#[tyle::export]
pub fn alert_state() -> AlertState {
    UI.with_borrow(|ui| {
        let Fixture::Alert(view) = ui.as_ref().unwrap().view() else {
            panic!("mount alert first")
        };
        AlertState {
            open: view.open,
            actions: view.actions.clone(),
        }
    })
}
