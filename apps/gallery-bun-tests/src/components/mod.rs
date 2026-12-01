use std::any::Any;

use napi::bindgen_prelude::{Error, Result};
use plico_runtime::HostView;

use crate::{
    fixtures::Fixture,
    session::{Session, test_error},
};

mod accessibility;
mod alert;
mod attachment;
mod calendar;
mod component_kit;
mod fields;
mod mobile_back;
mod mobile_navigation;
mod pointer;
mod selection;
mod shortcuts;
mod sidebar;
mod toolbar;
mod workspace;

impl Session {
    fn mount_component(view: impl HostView + 'static, width: u32, height: u32) -> Result<Self> {
        Self::mount_sized(Fixture::Component(Box::new(view)), width, height)
    }

    fn component<T: Any>(&self) -> Result<&T> {
        if let Fixture::Component(view) = self.tester.view()
            && let Some(view) = (view.as_ref() as &dyn Any).downcast_ref::<T>()
        {
            return Ok(view);
        }
        Err(Error::from_reason(
            "operation requires its component fixture",
        ))
    }

    fn update_component<T: Any>(&mut self, update: impl FnOnce(&mut T)) -> Result<()> {
        self.component::<T>()?;
        self.tester
            .update_view(|fixture| {
                if let Fixture::Component(view) = fixture
                    && let Some(view) = (view.as_mut() as &mut dyn Any).downcast_mut::<T>()
                {
                    update(view);
                }
            })
            .map_err(test_error)
    }
}
