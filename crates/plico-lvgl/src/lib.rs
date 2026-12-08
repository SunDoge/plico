//! A small backend experiment: Plico declarations → native LVGL widgets.
//!
//! Enable `native` on stable Rust and provide lightvgl-sys's
//! `DEP_LV_CONFIG_PATH` pointing at `crates/plico-lvgl/config`. Kinds without
//! a native implementation return an explicit error; this is not a complete
//! renderer or an embedded port. See `docs/lvgl.md` in the repository.
#![allow(unsafe_code)]

#[cfg(any(feature = "tree", test))]
mod projection;

#[cfg(feature = "external")]
mod ffi;
#[cfg(feature = "external")]
pub use ffi::{Driver, Snapshot};
#[cfg(feature = "external")]
pub use lightvgl_sys;

#[cfg(feature = "tree")]
mod native;
#[cfg(feature = "tree")]
mod text_field;
#[cfg(feature = "tree")]
mod tree;
#[cfg(feature = "tree")]
pub use native::{Error, Stats};
#[cfg(feature = "tree")]
pub use text_field::{TextField, text_field};
#[cfg(feature = "tree")]
pub use tree::TreeAdapter;
