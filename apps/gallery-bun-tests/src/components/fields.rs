use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::prelude::*;
use plico_runtime::HostView;

use crate::session::Session;

struct NumberField {
    value: f64,
}

impl HostView for NumberField {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).children(|cx| {
            number_input(cx, "Count", &mut self.value, 0., 10., 0.5);
            button(cx).text("Outside");
        });
    }
}

#[napi]
pub fn mount_number_field(initial: f64) -> Result<Session> {
    Session::mount_component(NumberField { value: initial }, 360, 180)
}

#[napi]
impl Session {
    #[napi]
    pub fn number_field_value(&self) -> Result<f64> {
        Ok(self.component::<NumberField>()?.value)
    }
}

struct Files {
    name: String,
    changes: usize,
    other_clicks: usize,
}

impl HostView for Files {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).padding(10.).gap(10.).children(|cx| {
            if editable_text(cx, &mut self.name).changed() {
                self.changes += 1;
            }
            if button(cx).text("Other").clicked() {
                self.other_clicks += 1;
            }
        });
    }
}

#[napi]
pub fn mount_editable_filename(name: String) -> Result<Session> {
    Session::mount_component(
        Files {
            name,
            changes: 0,
            other_clicks: 0,
        },
        420,
        160,
    )
}

#[napi(object, object_from_js = false)]
pub struct FilenameState {
    pub name: String,
    pub changes: u32,
    pub other_clicks: u32,
}

#[napi]
impl Session {
    #[napi]
    pub fn filename_state(&self) -> Result<FilenameState> {
        let view = self.component::<Files>()?;
        Ok(FilenameState {
            name: view.name.clone(),
            changes: view.changes as u32,
            other_clicks: view.other_clicks as u32,
        })
    }
}
