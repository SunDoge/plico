use std::any::Any;

use gallery::{Gallery, component_preview::ComponentPreview};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{
    FrameTime, Theme, UiContext,
    widgets::{slider, switch},
};
use plico_app_host::NativeApp;
use plico_runtime::{HostView, KeyEvent};

use crate::session::Session;

pub(crate) trait ComponentFixture: HostView + Any {}
impl<T: HostView + Any> ComponentFixture for T {}

pub(crate) enum Fixture {
    Component(Box<dyn ComponentFixture>),
    Gallery(Box<NativeApp<Gallery>>),
    Slider { config: SliderConfig, value: f64 },
    Switch { checked: bool, disabled: bool },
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
            _ => false,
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
            Self::Slider { config, value } => {
                let length = config.length as f32;
                let (width, height) = if config.vertical {
                    (24., length)
                } else {
                    (length, 24.)
                };
                slider(cx, "Volume", value, 0.0..=100.0)
                    .step(config.step)
                    .vertical(config.vertical)
                    .disabled(config.disabled)
                    .width(width)
                    .height(height);
            }
            Self::Switch { checked, disabled } => {
                switch(cx, "Notifications", checked).disabled(*disabled);
            }
        }
    }
}

#[napi(object)]
pub struct SliderConfig {
    pub initial: f64,
    pub step: f64,
    pub vertical: bool,
    pub disabled: bool,
    pub length: f64,
}

#[napi(object)]
pub struct SwitchConfig {
    pub initial: bool,
    pub disabled: bool,
}

#[napi]
pub fn preview_names() -> Vec<String> {
    ComponentPreview::slugs().map(str::to_owned).collect()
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
pub fn mount_slider(config: SliderConfig) -> Result<Session> {
    if !(0.0..=100.0).contains(&config.initial)
        || !config.step.is_finite()
        || config.step <= 0.
        || !(config.length as f32).is_finite()
        || config.length < 1.
    {
        return Err(Error::from_reason(
            "slider requires an initial value in [0, 100], a positive finite step, and a finite length of at least one pixel",
        ));
    }
    Session::mount(Fixture::Slider {
        value: config.initial,
        config,
    })
}

#[napi]
pub fn mount_switch(config: SwitchConfig) -> Result<Session> {
    Session::mount(Fixture::Switch {
        checked: config.initial,
        disabled: config.disabled,
    })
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
