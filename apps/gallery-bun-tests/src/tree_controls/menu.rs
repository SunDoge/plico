//! Drive retained text editing through the same effect protocol as the desktop shell.

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{
    EffectCompletion, EffectRequest, FrameSource,
    platform::{EffectPayload, EffectResult},
};
use plico_runtime::testing::{native_menu_choice, native_menu_labels};

use super::{TreeSession, test_error};

impl TreeSession {
    fn collect_native_menu(&mut self) -> Result<()> {
        while let Some(mut request) = self.tester.source.take_effect() {
            if let Some(completion) = self.clipboard.complete_effect(&mut request) {
                self.tester.source.complete_effect(completion);
            } else if matches!(request.payload, EffectPayload::ContextMenuShow(_)) {
                if let Some(previous) = self.native_menu.replace(request) {
                    self.finish_native_menu(previous, None);
                }
            } else {
                return Err(Error::from_reason(
                    "unexpected effect from retained menu fixture",
                ));
            }
        }
        Ok(())
    }

    fn finish_native_menu(&mut self, request: EffectRequest, command: Option<String>) {
        self.tester.source.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ContextMenuSelection(command),
        });
    }
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn menu(&mut self) -> Result<Option<Vec<String>>> {
        self.collect_native_menu()?;
        Ok(self.native_menu.as_ref().and_then(|request| {
            let EffectPayload::ContextMenuShow(menu) = &request.payload else {
                return None;
            };
            Some(native_menu_labels(&menu.items))
        }))
    }

    #[napi]
    pub fn choose_menu_item(&mut self, path: Vec<String>) -> Result<()> {
        self.collect_native_menu()?;
        let Some(request) = &self.native_menu else {
            return Err(Error::from_reason("no retained menu is open"));
        };
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            unreachable!("only context menu effects are retained");
        };
        let path: Vec<_> = path.iter().map(String::as_str).collect();
        let command = native_menu_choice(&menu.items, &path).map_err(test_error)?;
        let request = self.native_menu.take().unwrap();
        self.finish_native_menu(request, Some(command));
        self.collect_native_menu()?;
        self.tester.frame();
        Ok(())
    }

    #[napi]
    pub fn close_menu(&mut self) -> Result<()> {
        self.collect_native_menu()?;
        if let Some(request) = self.native_menu.take() {
            self.finish_native_menu(request, None);
        }
        self.tester.frame();
        Ok(())
    }
}
