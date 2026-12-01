//! Inspect context menus and choose commands through the headless host.
use crate::session::{Session, test_error};
use napi::bindgen_prelude::Result;
use napi_derive::napi;

#[napi]
impl Session {
    #[napi]
    pub fn menu(&mut self) -> Result<Option<Vec<String>>> {
        self.tester.menu().map_err(test_error)
    }

    #[napi]
    pub fn choose_menu_item(&mut self, path: Vec<String>) -> Result<()> {
        let labels: Vec<_> = path.iter().map(String::as_str).collect();
        self.tester.choose_menu_item(&labels).map_err(test_error)
    }

    #[napi]
    pub fn close_menu(&mut self) -> Result<()> {
        self.tester.close_menu().map_err(test_error)
    }
}
