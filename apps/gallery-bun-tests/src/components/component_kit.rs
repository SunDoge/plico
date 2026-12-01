use gallery::{Gallery, Page, i18n};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{Localizer, Router, ViewNode};
use plico_app_host::NativeApp;

use crate::{fixtures::Fixture, session::Session};

#[napi]
pub fn mount_gallery_component_kit() -> Result<Session> {
    Session::mount_sized(
        Fixture::Gallery(Box::new(NativeApp(Gallery {
            router: Router::new(Page::ComponentKit),
            ..Default::default()
        }))),
        1280,
        1000,
    )
}

#[napi(object, object_from_js = false)]
pub struct ComponentKitState {
    pub page: u32,
    pub pinned: bool,
    pub cleared: bool,
    pub tag: bool,
    pub notice: bool,
    pub smoothing: f64,
    pub remove_rust_label: String,
}

fn collect_corner_smoothing(nodes: &[ViewNode], radius: f32, output: &mut Vec<f64>) {
    for node in nodes {
        if node.style.radius == radius {
            output.push(f64::from(node.style.corner_smoothing));
        }
        collect_corner_smoothing(&node.children, radius, output);
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn component_kit_state(&self) -> Result<ComponentKitState> {
        let Fixture::Gallery(app) = self.tester.view() else {
            return Err(Error::from_reason("operation requires the Gallery"));
        };
        let state = &app.0.component_kit;
        Ok(ComponentKitState {
            page: state.page as u32,
            pinned: state.pinned,
            cleared: state.cleared,
            tag: state.tag,
            notice: state.notice,
            smoothing: state.smoothing,
            remove_rust_label: i18n::catalog(app.0.language).remove_token("Rust"),
        })
    }

    #[napi]
    pub fn declared_corner_smoothing(&self, radius: f64) -> Vec<f64> {
        let mut output = Vec::new();
        collect_corner_smoothing(&self.tester.declarations(), radius as f32, &mut output);
        output
    }
}
