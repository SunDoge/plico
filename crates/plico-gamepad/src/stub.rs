use super::{Devices, Error};
pub(super) struct Backend;
impl Backend {
    pub fn new() -> Result<Self, Error> {
        Ok(Self)
    }
    pub fn poll(&mut self, _: &mut Devices) {}
}
