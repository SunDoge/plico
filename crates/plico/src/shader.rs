//! Portable authored shader parameters; GPU validation and resources belong to the host.
/// Framework-owned shader whose host contract includes behavior beyond raw WGSL.
/// Application shaders remain ordinary [`ShaderAsset`] values with no builtin tag.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ShaderBuiltin {
    /// Plico's MyGO-style liquid-glass material. The host resolves its fixed
    /// Gaussian sigma once from the final surface size and material values.
    LiquidGlass,
}

#[derive(Clone, Copy, Debug)]
pub struct ShaderAsset {
    source: &'static str,
    source_path: Option<&'static str>,
    module: bool,
    /// The effect samples what is painted behind it (mygo's scene.Effect
    /// Backdrop): the host binds the region's rendered content as an input.
    reads_backdrop: bool,
    prefilter_backdrop: Option<f32>,
    builtin: Option<ShaderBuiltin>,
}
impl ShaderAsset {
    #[doc(hidden)]
    pub const SKELETON: Self = crate::shader_asset!("../assets/materials/skeleton.wgsl");

    pub const fn new(source: &'static str) -> Self {
        Self {
            source,
            source_path: None,
            module: false,
            reads_backdrop: false,
            prefilter_backdrop: None,
            builtin: None,
        }
    }
    pub const fn module(source: &'static str) -> Self {
        Self {
            source,
            source_path: None,
            module: true,
            reads_backdrop: false,
            prefilter_backdrop: None,
            builtin: None,
        }
    }
    /// Declare that the effect's `plico_effect` calls `plico.backdrop_at(uv)`.
    /// Backdrop readers see everything painted before them. Hosts with bounded
    /// input dependencies may preserve unchanged pixels; unknown consumers keep
    /// conservative full damage (mygo's scene.Effect.Backdrop).
    pub const fn read_backdrop(mut self) -> Self {
        self.reads_backdrop = true;
        self
    }
    /// Request area-prefiltered levels up to a maximum logical-pixel sigma.
    /// This also enables backdrop reading. The host owns all transient levels.
    pub const fn prefilter_backdrop(mut self, max_sigma: f32) -> Self {
        self.reads_backdrop = true;
        self.prefilter_backdrop = Some(max_sigma);
        self
    }
    pub const fn backdrop_prefiltered(self) -> Option<f32> {
        self.prefilter_backdrop
    }
    pub(crate) const fn builtin(mut self, builtin: ShaderBuiltin) -> Self {
        self.builtin = Some(builtin);
        self
    }
    pub const fn builtin_kind(self) -> Option<ShaderBuiltin> {
        self.builtin
    }
    pub const fn reads_backdrop(self) -> bool {
        self.reads_backdrop
    }
    /// Attach the authored resource path for tooling and diagnostics.
    /// This is metadata only; it does not read or watch the file at runtime.
    pub const fn with_source_path(mut self, path: &'static str) -> Self {
        self.source_path = Some(path);
        self
    }
    pub const fn source_path(self) -> Option<&'static str> {
        self.source_path
    }
    pub const fn source(self) -> &'static str {
        self.source
    }
    pub const fn is_module(self) -> bool {
        self.module
    }
}
/// Embed a WGSL effect function, or a complete module with `module, "path.wgsl"`.
/// Paths are relative to the invoking Rust source file, as with `include_str!`.
#[macro_export]
macro_rules! shader_asset {
    (module, $path:literal) => {
        $crate::ShaderAsset::module(include_str!($path)).with_source_path($path)
    };
    ($path:literal) => {
        $crate::ShaderAsset::new(include_str!($path)).with_source_path($path)
    };
}
/// A named WGSL scalar/vector parameter. Layout is resolved by the host from
/// WGSL; Rust struct memory and padding are never uploaded as uniforms.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ShaderValue {
    /// One WGSL f32 scalar.
    Float(f32),
    /// One WGSL vec2f.
    Vec2([f32; 2]),
    /// One WGSL vec3f; adjacent fields retain their own WGSL offsets.
    Vec3([f32; 3]),
    /// One WGSL vec4f.
    Vec4([f32; 4]),
}
impl ShaderValue {
    /// Consecutive components, excluding any WGSL layout padding.
    pub fn components(&self) -> &[f32] {
        match self {
            Self::Float(v) => std::slice::from_ref(v),
            Self::Vec2(v) => v,
            Self::Vec3(v) => v,
            Self::Vec4(v) => v,
        }
    }
}
impl From<f32> for ShaderValue {
    fn from(v: f32) -> Self {
        Self::Float(v)
    }
}
impl From<[f32; 2]> for ShaderValue {
    fn from(v: [f32; 2]) -> Self {
        Self::Vec2(v)
    }
}
impl From<[f32; 3]> for ShaderValue {
    fn from(v: [f32; 3]) -> Self {
        Self::Vec3(v)
    }
}
impl From<[f32; 4]> for ShaderValue {
    fn from(v: [f32; 4]) -> Self {
        Self::Vec4(v)
    }
}
/// A retained, clock-driven transition for one scalar shader value.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShaderTransition {
    pub index: usize,
    pub milliseconds: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    // Use this source file to check embedding/metadata without introducing a GPU
    // dependency into the portable UI crate. Validation belongs to the host.
    const EFFECT: ShaderAsset = crate::shader_asset!("shader.rs");
    const MODULE: ShaderAsset = crate::shader_asset!(module, "shader.rs");

    #[test]
    fn backdrop_prefilter_is_opt_in() {
        assert_eq!(ShaderAsset::new("source").backdrop_prefiltered(), None);
        let asset = ShaderAsset::new("source").prefilter_backdrop(8.);
        assert!(asset.reads_backdrop());
        assert_eq!(asset.backdrop_prefiltered(), Some(8.));
    }
    #[test]
    fn embedded_assets_preserve_source_and_interface() {
        assert_eq!(EFFECT.source(), include_str!("shader.rs"));
        assert_eq!(MODULE.source(), EFFECT.source());
        assert_eq!(EFFECT.source_path(), Some("shader.rs"));
        assert_eq!(MODULE.source_path(), EFFECT.source_path());
        assert!(!EFFECT.is_module());
        assert!(MODULE.is_module());
        assert_eq!(ShaderAsset::new("inline").source_path(), None);
    }
}
