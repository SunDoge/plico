use std::any::Any;

use gallery::component_preview::ComponentPreview;
use napi_derive::napi;
use plico::UiContext;
use plico_runtime::{HostView, KeyEvent};

pub(crate) trait ComponentFixture: HostView + Any {}
impl<T: HostView + Any> ComponentFixture for T {}

pub(crate) struct Fixture(pub(crate) Box<dyn ComponentFixture>);

impl HostView for Fixture {
    fn on_unhandled_key(&mut self, event: &KeyEvent) -> bool {
        self.0.on_unhandled_key(event)
    }

    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.0.show(cx);
    }
}

#[napi]
pub fn preview_names() -> Vec<String> {
    ComponentPreview::slugs().map(str::to_owned).collect()
}

#[napi]
pub fn retained_preview_names() -> Vec<String> {
    ComponentPreview::retained_slugs()
        .map(str::to_owned)
        .collect()
}
