use std::any::Any;

use napi::bindgen_prelude::{Error, Result};
use plico_runtime::HostView;

use crate::{
    fixtures::Fixture,
    session::{Session, test_error},
};

mod accessibility;
mod attachment;
mod mobile_back;
mod mobile_navigation;
mod selection;
mod shortcuts;

impl Session {
    fn mount_component(view: impl HostView + 'static, width: u32, height: u32) -> Result<Self> {
        Self::mount_sized(Fixture(Box::new(view)), width, height)
    }

    fn component<T: Any>(&self) -> Result<&T> {
        (self.tester.view().0.as_ref() as &dyn Any)
            .downcast_ref::<T>()
            .ok_or_else(|| Error::from_reason("operation requires its component fixture"))
    }

    fn update_component<T: Any>(&mut self, update: impl FnOnce(&mut T)) -> Result<()> {
        self.component::<T>()?;
        self.tester
            .update_view(|fixture| {
                if let Some(view) = (fixture.0.as_mut() as &mut dyn Any).downcast_mut::<T>() {
                    update(view);
                }
            })
            .map_err(test_error)
    }
}
