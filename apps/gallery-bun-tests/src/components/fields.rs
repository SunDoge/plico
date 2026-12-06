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
