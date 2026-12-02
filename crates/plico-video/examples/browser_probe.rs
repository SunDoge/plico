//! Real-browser probe used by web/smoke.cjs. Decoded pixels cross the public
//! Rust Bitmap API before the probe reports the center of each presented frame.
#![cfg(all(target_arch = "wasm32", target_os = "unknown"))]

use plico_video::BrowserVideoPlayer;
use std::{cell::Cell, rc::Rc, time::Duration};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Probe {
    player: BrowserVideoPlayer,
    wakes: Rc<Cell<u32>>,
}

#[wasm_bindgen]
impl Probe {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<Probe, JsError> {
        let wakes = Rc::new(Cell::new(0u32));
        let notify = wakes.clone();
        let player = BrowserVideoPlayer::from_bytes(bytes, "", move || {
            notify.set(notify.get().wrapping_add(1));
        })?;
        Ok(Self { player, wakes })
    }
    pub fn from_url(url: &str) -> Result<Probe, JsError> {
        let wakes = Rc::new(Cell::new(0u32));
        let notify = wakes.clone();
        let player = BrowserVideoPlayer::from_url(url, move || {
            notify.set(notify.get().wrapping_add(1));
        })?;
        Ok(Self { player, wakes })
    }
    pub fn wakes(&self) -> u32 {
        self.wakes.get()
    }
    pub fn state(&self) -> String {
        format!("{:?}", self.player.state())
    }
    pub fn position(&self) -> f64 {
        self.player.position().as_secs_f64()
    }
    pub fn duration(&self) -> f64 {
        self.player.duration().unwrap_or_default().as_secs_f64()
    }
    pub fn color(&self) -> Result<Option<u32>, JsError> {
        let Some(bitmap) = self.player.take_frame()? else {
            return Ok(None);
        };
        let [w, h] = bitmap.dimensions();
        let i = ((h / 2 * w + w / 2) * 4) as usize;
        let p = &bitmap.pixels()[i..i + 3];
        Ok(Some(u32::from_be_bytes([0, p[0], p[1], p[2]])))
    }
    pub fn play(&self) {
        self.player.play();
    }
    pub fn pause(&self) {
        self.player.pause();
    }
    pub fn playing(&self) -> bool {
        self.player.playing()
    }
    pub fn muted(&self) -> bool {
        self.player.muted()
    }
    pub fn mute(&self, yes: bool) {
        self.player.set_muted(yes);
    }
    pub fn seek(&self, seconds: f64) -> Result<(), JsError> {
        Ok(self.player.seek(Duration::try_from_secs_f64(seconds)?)?)
    }
    pub fn rate(&self, rate: f64) -> Result<(), JsError> {
        Ok(self.player.set_rate(rate)?)
    }
    pub fn speed(&self) -> f64 {
        self.player.rate()
    }
    pub fn volume(&self, v: f64) {
        self.player.set_volume(v);
    }
    pub fn gain(&self) -> f64 {
        self.player.volume()
    }
    pub fn looping(&self, enabled: bool) {
        self.player.set_loop(enabled);
    }
    pub fn presentation(&self, visible: bool, reduced: bool) {
        self.player.set_presentation(visible, reduced);
    }
    pub fn close(&self) {
        self.player.close();
    }
}
