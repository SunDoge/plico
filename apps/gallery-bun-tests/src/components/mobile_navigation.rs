use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{
    UiContext,
    widgets::mobile::{BottomBarOptions, Destination, bottom_bar},
};
use plico_runtime::HostView;

use crate::session::Session;

#[derive(Default)]
struct Navigation {
    selected: usize,
    inset: f32,
}

impl HostView for Navigation {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let destinations = ["Files", "Settings"].map(|label| Destination {
            label,
            icon: None,
            badge: "",
        });
        bottom_bar(
            cx,
            &mut self.selected,
            &destinations,
            BottomBarOptions {
                label: Some("Destinations"),
                bottom_inset: self.inset,
                ..Default::default()
            },
        );
    }
}

#[napi]
pub fn mount_mobile_navigation() -> Result<Session> {
    Session::mount_component(Navigation::default(), 390, 640)
}

#[napi]
impl Session {
    #[napi]
    pub fn set_navigation_inset(&mut self, inset: f64) -> Result<()> {
        self.update_component::<Navigation>(|nav| nav.inset = inset as f32)
    }
}
