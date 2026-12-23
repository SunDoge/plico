//! Typed Tyle UI declarations rendered by the ordinary retained Plico tree.
// Resolve the same absolute path in #[tyle_widget] here and in downstream crates.
extern crate self as plico_tyle;

mod assets;
mod bindings;
mod canvas;
mod drag_drop;
mod host;
pub use assets::UiAssets;
pub use host::{UiHost, UiRequest, UiSlot, UiSlots};
mod content;
mod frame;
mod indicators;
use content::memo;
#[cfg(feature = "bytecode")]
mod bundle;
mod native;
#[cfg(feature = "packages")]
mod packages;
#[cfg(feature = "bytecode")]
pub use bundle::UiPackage;
#[cfg(all(feature = "packages", feature = "bytecode"))]
mod generate;
#[cfg(all(feature = "packages", feature = "bytecode"))]
pub use generate::{BuiltPackage, build_package, builtin_sdk};
mod panel;
mod primitives;
pub use panel::{ScriptPanel, ScriptView};
#[cfg(feature = "watch")]
mod watch;
pub use frame::FrameScript;
pub use native::NativeComponents;
pub use plico_macros::tyle_widget;
#[cfg(feature = "watch")]
pub use watch::{LiveScript, ReloadError};

use bindings::Bindings;
use content::Content;
#[cfg(feature = "compiler")]
use content::{UiAlign, UiBuilder, UiColor, UiJustify, UiKind, UiProperty};
#[cfg(feature = "desktop")]
pub use plico_desktop as desktop;

use snafu::Snafu;
use tyle::Module;
#[cfg(feature = "compiler")]
use tyle::Tyle;
const MAX_DEPTH: usize = 64;
const MAX_NODES: usize = 4096;
const FUEL: u64 = 1_000_000;

#[derive(Debug, Snafu)]
pub enum ScriptError {
    #[cfg(feature = "compiler")]
    #[snafu(display("Tyle compilation failed: {source}"))]
    Compile { source: tyle::Diagnostic },
    #[cfg(feature = "bytecode")]
    #[snafu(transparent)]
    Bytecode { source: tyle::vm::ImageError },
    #[snafu(display("Tyle entry point failed: {source}"))]
    Entry { source: tyle::Trap },
    #[snafu(display("Tyle execution failed: {source}"))]
    Execution { source: tyle::Failure },
    #[snafu(display("Tyle UI declaration is invalid: {detail}"))]
    Invalid { detail: String },
}

impl ScriptError {
    fn invalid(detail: &str) -> Self {
        Self::Invalid {
            detail: detail.into(),
        }
    }
    fn entry(source: tyle::Trap) -> Self {
        Self::Entry { source }
    }
    fn execution(source: tyle::Failure) -> Self {
        Self::Execution { source }
    }
}

#[cfg(feature = "compiler")]
fn compile_module(source: &str, extra: &str) -> Result<Module, ScriptError> {
    Module::compile(ui_source(source, extra)).map_err(|source| ScriptError::Compile { source })
}

#[cfg(feature = "compiler")]
fn ui_source(source: &str, extra: &str) -> String {
    [
        crate::content::value_types(false),
        host::UiCommand::declaration(),
        UiColor::declaration(),
        UiAlign::declaration(),
        UiJustify::declaration(),
        UiKind::declaration(),
        UiProperty::declaration(),
        UiBuilder::declaration(),
        extra.into(),
        // Project visibility is implicit in the single-file grammar.
        crate::content::ui_api((!source.is_empty()).then_some(source)).replace("pub ", ""),
        include_str!("scopes.tyl").into(),
        source.into(),
    ]
    .join("\n")
}

#[cfg(feature = "bytecode")]
pub fn load_bytecode(bytes: &[u8]) -> Result<Module, ScriptError> {
    Ok(Module::from_verified(
        tyle::vm::VerifiedModule::from_bytecode(bytes)?,
    ))
}
