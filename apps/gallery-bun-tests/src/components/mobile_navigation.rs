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
    pub fn set_safe_area(&mut self, top: f64, right: f64, bottom: f64, left: f64) -> Result<()> {
        self.tester
            .dispatch_event(plico_renderer::UiEvent::WindowMetrics(
                plico_renderer::WindowMetrics {
                    safe_area: plico::Edges::new(
                        top as f32,
                        right as f32,
                        bottom as f32,
                        left as f32,
                    ),
                    ..Default::default()
                },
            ))
            .map(drop)
            .map_err(crate::session::test_error)
    }
}
