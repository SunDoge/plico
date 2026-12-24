//! The VM side of an inspected package. No compiler or global registry.
use crate::{NativeComponents, ScriptError, ScriptPanel};
use tyle::{Module, Tyle};

pub(crate) type Install = fn(NativeComponents) -> Result<NativeComponents, ScriptError>;

/// Verified on load. The generated function pointers are the only references
/// to optional native widgets in a bytecode-only consumer.
#[derive(Clone, Copy)]
pub struct UiPackage<'a> {
    bytes: &'a [u8],
    bindings: &'a [Install],
}

impl<'a> UiPackage<'a> {
    #[doc(hidden)]
    pub const fn new(bytes: &'a [u8], bindings: &'a [Install]) -> Self {
        Self { bytes, bindings }
    }

    pub fn load(self) -> Result<(Module, NativeComponents), ScriptError> {
        let module = crate::load_bytecode(self.bytes)?;
        let controls = self
            .bindings
            .iter()
            .try_fold(NativeComponents::default(), |set, install| install(set))?;
        Ok((module, controls))
    }

    pub fn panel<S: Tyle>(self, snapshot: S) -> Result<ScriptPanel<S>, ScriptError> {
        let (module, controls) = self.load()?;
        ScriptPanel::from_module(module, snapshot, controls)
    }
}

/// Include both outputs of `BuiltPackage::write` from Cargo's OUT_DIR.
#[macro_export]
macro_rules! include_package {
    ($name:literal) => {{
        #[allow(unused_imports)]
        use $crate::NativeComponents as PlicoNative;
        const PACKAGE: $crate::UiPackage<'static> = $crate::UiPackage::new(
            include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".tyb")),
            include!(concat!(env!("OUT_DIR"), "/", $name, ".bindings.rs")),
        );
        PACKAGE
    }};
}
