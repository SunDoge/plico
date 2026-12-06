use std::any::Any;

use gallery::{Gallery, component_preview::ComponentPreview};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{FrameTime, Theme, UiContext};
use plico_app_host::NativeApp;
use plico_runtime::{HostView, KeyEvent};

use crate::session::Session;

pub(crate) trait ComponentFixture: HostView + Any {}
impl<T: HostView + Any> ComponentFixture for T {}

pub(crate) enum Fixture {
    Component(Box<dyn ComponentFixture>),
    Gallery(Box<NativeApp<Gallery>>),
}

impl HostView for Fixture {
    fn set_frame_time(&mut self, time: FrameTime) {
        if let Self::Gallery(app) = self {
            app.set_frame_time(time);
        }
    }

    fn on_unhandled_key(&mut self, event: &KeyEvent) -> bool {
        match self {
            Self::Gallery(app) => app.on_unhandled_key(event),
            Self::Component(view) => view.on_unhandled_key(event),
        }
    }

    fn theme(&self) -> Theme {
        match self {
            Self::Gallery(app) => app.theme(),
            _ => Theme::default(),
        }
    }

    fn show(&mut self, cx: &mut UiContext<'_>) {
        match self {
            Self::Gallery(app) => app.show(cx),
            Self::Component(view) => view.show(cx),
        }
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

#[napi]
pub fn mount_preview(slug: String) -> Result<Session> {
    let preview = ComponentPreview::from_slug(&slug)
        .ok_or_else(|| Error::from_reason(format!("unknown Gallery preview: {slug}")))?;
    Session::mount(Fixture::Gallery(Box::new(NativeApp(Gallery {
        component_preview: Some(preview),
        ..Default::default()
    }))))
}

#[napi]
pub fn mount_gallery() -> Result<Session> {
    Session::mount(Fixture::Gallery(Box::new(NativeApp(Gallery::default()))))
}

#[napi]
impl Session {
    /// Apply the Gallery's large-text preference to a running preview.
    #[napi]
    pub fn set_gallery_large_text(&mut self, enabled: bool) -> Result<()> {
        if !matches!(self.tester.view(), Fixture::Gallery(_)) {
            return Err(Error::from_reason("large text requires a Gallery preview"));
        }
        self.tester
            .update_view(|view| {
                if let Fixture::Gallery(app) = view {
                    app.0.large = enabled;
                }
            })
            .map_err(crate::session::test_error)
    }
}
