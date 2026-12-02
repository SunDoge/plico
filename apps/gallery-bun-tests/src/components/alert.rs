use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::prelude::*;
use plico_runtime::HostView;

use crate::session::Session;

struct Alert {
    state: ModalState,
    title: String,
    message: String,
    buttons: Vec<String>,
    actions: Vec<i32>,
    opener: bool,
}

impl HostView for Alert {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if self.opener && button(cx).text("Ask").clicked() {
            self.state.open();
        }
        let buttons: Vec<_> = self.buttons.iter().map(String::as_str).collect();
        let result = alert_dialog(cx, &mut self.state, &self.title, &self.message, &buttons);
        if result != -1 {
            self.actions.push(result);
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
}

#[napi]
pub fn mount_alert(config: AlertConfig) -> Result<Session> {
    let opener = config.opener.unwrap_or(false);
    let mut state = ModalState::default();
    if !opener {
        state.open();
    }
    Session::mount_component(
        Alert {
            title: config.title,
            message: config.message,
            buttons: config.buttons,
            state,
            actions: Vec::new(),
            opener,
        },
        config.width,
        config.height,
    )
}

#[napi(object, object_from_js = false)]
pub struct AlertState {
    pub open: bool,
    pub actions: Vec<i32>,
}

#[napi]
impl Session {
    #[napi]
    pub fn alert_state(&self) -> Result<AlertState> {
        let alert = self.component::<Alert>()?;
        Ok(AlertState {
            open: alert.state.is_open(),
            actions: alert.actions.clone(),
        })
    }
}
