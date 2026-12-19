//! Typed Tyle UI declarations rendered by the ordinary retained Plico tree.
mod bindings;
mod content;
mod frame;
mod native;
mod panel;
pub use panel::{ScriptPanel, ScriptView};
#[cfg(feature = "watch")]
mod watch;
pub use frame::FrameScript;
pub use native::NativeComponents;
#[cfg(feature = "watch")]
pub use watch::{LiveScript, ReloadError};

use bindings::Bindings;
use content::{Content, UiAlign, UiBuilder, UiColor, UiJustify, UiKind, UiProperty};
#[cfg(feature = "desktop")]
pub use plico_desktop as desktop;

use snafu::Snafu;
use tyle::{Module, Tyle};
const MAX_DEPTH: usize = 64;
const MAX_NODES: usize = 4096;
const FUEL: u64 = 1_000_000;

#[derive(Debug, Snafu)]
pub enum ScriptError {
    #[snafu(display("Tyle compilation failed: {source}"))]
    Compile { source: tyle::Diagnostic },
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

fn compile_module(source: &str, extra: &str) -> Result<Module, ScriptError> {
    let source = [
        UiColor::declaration(),
        UiAlign::declaration(),
        UiJustify::declaration(),
        UiKind::declaration(),
        UiProperty::declaration(),
        UiBuilder::declaration(),
        extra.into(),
        include_str!("ui.tyl").into(),
        source.into(),
    ]
    .join("\n");
    Module::compile(source).map_err(|source| ScriptError::Compile { source })
}
