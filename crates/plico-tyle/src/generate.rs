//! Cargo build-time selection for Plico's typed, UI-thread native adapters.
use std::{fs, io, path::Path};

use crate::{NativeComponents, ScriptError, UiPackage, bundle::Install};
use tyle::Tyle;
use tyle_compiler::inspect;

// Read the VM names from the actual registrations. Only Rust identifiers from
// this catalog can enter generated code, never strings from a script.
macro_rules! catalog {
    ($($method:ident),* $(,)?) => {
        &[$((stringify!($method), NativeComponents::$method)),*]
    };
}

const PRIMITIVES: &[(&str, Install)] = catalog![
    with_modal,
    with_popover,
    with_tabs,
    with_radio_group,
    with_segmented,
    with_select,
    with_menu,
    with_slider,
    with_text_input,
    with_progress_bar,
    with_progress_ring,
    with_icon,
    with_svg,
    with_image,
    with_bitmap,
    with_net_image,
    with_shader,
    with_shader_options,
    with_scroll_edge,
    with_canvas,
    with_shortcuts,
    with_environment,
    with_drag_area,
    with_drag_drop_scope,
    with_drag_source,
    with_drop_target,
    with_backdrop_blur,
    with_host_slot,
];

fn builtin_components() -> Result<NativeComponents, ScriptError> {
    let mut sdk = NativeComponents::default();
    for (index, &(_, install)) in PRIMITIVES.iter().enumerate() {
        sdk = install(sdk)?;
        if sdk.names().len() != index + 1 {
            return Err(ScriptError::invalid(
                "each factory must install exactly one primitive",
            ));
        }
    }
    Ok(sdk)
}

/// Complete single-file prelude for editors and SDK validation. Build tools only.
/// Applications still select reachable controls through `build_package`.
pub fn builtin_sdk<S: Tyle>() -> Result<String, ScriptError> {
    Ok(crate::ui_source("", &builtin_components()?.sdk::<S>()?))
}

/// Compile with the built-in SDK, keeping all branches reachable from the
/// supplied host entry points. Include every callback invoked by Rust.
pub fn build_package<S: Tyle>(
    root: &Path,
    path: &str,
    entries: &[&str],
) -> Result<BuiltPackage, ScriptError> {
    if entries.is_empty() {
        return Err(ScriptError::invalid("specify at least one UI entry"));
    }
    let sdk = builtin_components()?;
    let ir = sdk.compile_verified::<S>(root, path)?.into_verified_ir();
    let ir = inspect::prune(ir, entries).map_err(|source| ScriptError::Compile { source })?;
    let report =
        inspect::analyze(&ir, entries).map_err(|source| ScriptError::Compile { source })?;
    let mut imports = report.host_functions.reachable;
    // These four grants are provided by the shared declaration protocol.
    for core in [
        "__plico_declare",
        "__plico_keyed",
        "__plico_memo",
        "__plico_close",
    ] {
        imports.remove(core);
    }

    let mut bindings = Vec::new();
    let mut source = String::from("&[\n");
    for (name, &(method, install)) in sdk.names().zip(PRIMITIVES) {
        if imports.remove(format!("__native_{name}").as_str()) {
            source.push_str(&format!("    PlicoNative::{method},\n"));
            bindings.push(install);
        }
    }
    if let Some(name) = imports.first() {
        return Err(ScriptError::invalid(&format!(
            "unmapped UI host import: {name}"
        )));
    }
    source.push_str("]\n");
    Ok(BuiltPackage {
        bytes: ir.to_bytecode()?,
        bindings,
        source,
    })
}

/// Matched bytecode and native factories for a single UI package.
pub struct BuiltPackage {
    bytes: Vec<u8>,
    bindings: Vec<Install>,
    source: String,
}

impl BuiltPackage {
    /// Exercise the same selection before publishing the build artifacts.
    pub fn package(&self) -> UiPackage<'_> {
        UiPackage::new(&self.bytes, &self.bindings)
    }

    /// Write to Cargo's OUT_DIR for `include_package!("name")`.
    pub fn write(&self, out: &Path, name: &str) -> io::Result<()> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid UI output name",
            ));
        }
        fs::write(out.join(format!("{name}.tyb")), &self.bytes)?;
        fs::write(out.join(format!("{name}.bindings.rs")), &self.source)
    }
}
