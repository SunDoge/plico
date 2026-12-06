use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

pub(super) struct Alert {
    open: bool,
    config: AlertConfig,
    actions: Vec<i32>,
}

impl Alert {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        if self.config.opener.unwrap_or(false) && button("Ask").show(ui).clicked() {
            self.open = true;
        }
        let buttons: Vec<_> = self
            .config
            .buttons
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let mut button = AlertButton::new(label);
                if self
                    .config
                    .destructive
                    .as_ref()
                    .is_some_and(|items| items.contains(&(index as u32)))
                {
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

#[napi(object)]
pub struct AlertConfig {
    pub title: String,
    pub message: String,
    pub buttons: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub opener: Option<bool>,
    pub destructive: Option<Vec<u32>>,
}

#[napi]
pub fn mount_alert(config: AlertConfig) -> Result<TreeSession> {
    if config.width == 0 || config.height == 0 {
        return Err(Error::from_reason("alert viewport must be positive"));
    }
    let size = Size::new(config.width as f32, config.height as f32);
    let open = !config.opener.unwrap_or(false);
    let view = Controls::Alert(Alert {
        open,
        config,
        actions: Vec::new(),
    });
    Ok(TreeSession::mount(TreeTester::with_viewport(view, size)))
}

#[napi(object, object_from_js = false)]
pub struct AlertState {
    pub open: bool,
    pub actions: Vec<i32>,
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn alert_state(&self) -> Result<AlertState> {
        let Controls::Alert(alert) = self.tester.view() else {
            return Err(Error::from_reason("session does not contain an alert"));
        };
        Ok(AlertState {
            open: alert.open,
            actions: alert.actions.clone(),
        })
    }
}
