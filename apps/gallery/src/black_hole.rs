//! A small stylized cursor lens: a compact dark core and broad gravitational field.
//! Distortion stays local to the pointer; the rest of the UI is unchanged.
//! The overlay declares a backdrop-reading shader surface sized to the
//! window; the pointer flows through the declaration-time query.
pub(crate) mod retained;

#[cfg(not(target_arch = "wasm32"))]
static BLACK_HOLE: plico::ShaderAsset =
    plico::shader_asset!("../assets/shaders/black_hole.wgsl").read_backdrop();
