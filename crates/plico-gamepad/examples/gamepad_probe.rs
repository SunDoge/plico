//! Browser integration fixture for tests/bun/browser-gamepad.test.ts.
#![cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use plico_gamepad::{Axis, Button, Gamepads, Pad};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Probe {
    gamepads: Gamepads,
    held: Option<Pad>,
}
#[wasm_bindgen]
impl Probe {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Probe, JsValue> {
        Ok(Self {
            gamepads: Gamepads::new().map_err(|e| JsValue::from_str(&e.to_string()))?,
            held: None,
        })
    }
    pub fn poll(&mut self) -> usize {
        self.gamepads.poll().len()
    }
    pub fn remember(&mut self, n: usize) {
        self.held = Some(self.gamepads.poll()[n].clone());
    }
    pub fn name(&self) -> String {
        self.held.as_ref().unwrap().name().into()
    }
    pub fn connected(&self) -> bool {
        self.held.as_ref().unwrap().connected()
    }
    pub fn snapshot(&self) -> Vec<f32> {
        let s = self.held.as_ref().unwrap().state();
        vec![
            s.value(Button::South),
            s.value(Button::RightTrigger),
            s.axis(Axis::LeftX),
            s.axis(Axis::LeftY),
        ]
    }
}
