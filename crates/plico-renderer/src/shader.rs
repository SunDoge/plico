//! Backend-neutral validated shader effects and their retained scene data.

use std::sync::Arc;
#[cfg(target_has_atomic = "64")]
use std::sync::atomic::{AtomicU64, Ordering};

use naga::valid::{Capabilities, ValidationFlags, Validator};

const MAX_SOURCE_BYTES: usize = 64 * 1024;
const PARAMETER_COUNT: usize = 256;
const UNIFORM_FLOAT_COUNT: usize = PARAMETER_COUNT + 4;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(lo: f32, hi: f32, value: f32) -> f32 {
    let t = ((value - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn glass_parameter(frost: f32, mid: f32, clear: f32, clarity: f32) -> f32 {
    if clarity <= 0.5 {
        mix(frost, mid, clarity * 2.)
    } else {
        mix(mid, clear, (clarity - 0.5) * 2.)
    }
}

/// `.values()` carries finite f32 words, not arbitrary host-shared bytes. Validate
/// nested members too: accepting integer fields would reinterpret float bits.
fn validate_float_uniform(
    module: &naga::Module,
    root: naga::Handle<naga::Type>,
) -> Result<(), String> {
    let mut pending = vec![root];
    let mut visited = vec![false; module.types.len()];
    while let Some(ty) = pending.pop() {
        if std::mem::replace(&mut visited[ty.index()], true) {
            continue;
        }
        match &module.types[ty].inner {
            naga::TypeInner::Scalar(scalar)
            | naga::TypeInner::Vector { scalar, .. }
            | naga::TypeInner::Matrix { scalar, .. }
                if scalar.kind == naga::ScalarKind::Float && scalar.width == 4 => {}
            naga::TypeInner::Array { base, .. } => pending.push(*base),
            naga::TypeInner::Struct { members, .. } => {
                pending.extend(members.iter().map(|member| member.ty));
            }
            _ => {
                return Err(concat!(
                    "custom shader uniform data must contain only f32 scalars, vectors, ",
                    "matrices, arrays or structs; .values() uploads f32 words, ",
                    "so use explicit WGSL conversion for integer parameters"
                )
                .into());
            }
        }
    }
    Ok(())
}

/// Shared by the effect prelude and backends drawing analytic primitives.
pub const CAPSULE_WGSL: &str = include_str!("capsule.wgsl");

/// The same fitted corner used by the analytic renderer and backdrop effects.
pub const CONTINUOUS_CORNER_WGSL: &str = include_str!("continuous_corner.wgsl");

fn effect_parts(source: &str, backdrop: bool) -> [&str; 7] {
    let (corners, samples) = if backdrop {
        (CONTINUOUS_CORNER_WGSL, SHADER_BACKDROP_PREFIX)
    } else {
        ("", "")
    };
    [
        SHADER_PREFIX,
        corners,
        samples,
        "\n",
        source,
        "\n",
        SHADER_SUFFIX,
    ]
}

const SHADER_PREFIX: &str = concat!(
    include_str!("capsule.wgsl"),
    r#"
struct PlicoShaderUniforms {
    // x/y: physical output size, z: elapsed seconds, w: device scale.
    resolution_time_scale: vec4<f32>,
    values: array<vec4<f32>, 64>,
};

@group(0) @binding(0)
var<uniform> plico: PlicoShaderUniforms;

struct PlicoVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> PlicoVertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let position = positions[vertex_index];
    var output: PlicoVertexOutput;
    output.position = vec4<f32>(position, 0.0, 1.0);
    output.uv = position * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    return output;
}
"#
);

/// Additional prelude for effects that declared `read_backdrop`: the host
/// binds the region's already-painted content as a texture at group 1.
/// backdrop_at samples it at the surface's own top-left-origin uv, bilinearly;
/// outside the surface it returns transparent black, never repeating edges.
const SHADER_BACKDROP_PREFIX: &str = r#"
@group(1) @binding(0)
var plico_backdrop: texture_2d<f32>;
@group(1) @binding(1)
var plico_backdrop_sampler: sampler;
struct PlicoBackdropMapping {
    uv: vec4f,
    // Last available mip level of the filtered and original textures.
    max_lod: vec4f,
};
@group(1) @binding(2)
var<uniform> plico_backdrop_mapping: PlicoBackdropMapping;
@group(1) @binding(3)
var plico_backdrop_original: texture_2d<f32>;

fn backdrop_mapped_at_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let mapped = uv * plico_backdrop_mapping.uv.zw + plico_backdrop_mapping.uv.xy;
    let level = u32(clamp(lod,0.0,plico_backdrop_mapping.max_lod.x));
    let half_pixel = 0.5/vec2f(textureDimensions(plico_backdrop,level));
    return textureSampleLevel(
        plico_backdrop,
        plico_backdrop_sampler,
        clamp(mapped,half_pixel,vec2f(1.0)-half_pixel),
        lod,
    );
}

fn backdrop_at_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    if uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0 {
        return vec4<f32>(0.0);
    }
    return backdrop_mapped_at_lod(uv,lod);
}

fn backdrop_original_mapped_at_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let mapped = uv * plico_backdrop_mapping.uv.zw + plico_backdrop_mapping.uv.xy;
    let level = u32(clamp(lod,0.0,plico_backdrop_mapping.max_lod.y));
    let half_pixel = 0.5/vec2f(textureDimensions(plico_backdrop_original,level));
    return textureSampleLevel(
        plico_backdrop_original,
        plico_backdrop_sampler,
        clamp(mapped,half_pixel,vec2f(1.0)-half_pixel),
        lod,
    );
}

fn backdrop_at(uv: vec2<f32>) -> vec4<f32> {
    return backdrop_at_lod(uv, 0.0);
}
fn plico_backdrop_at_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {
    return backdrop_at_lod(uv,lod);
}
// Gaussian residual over a box-prefiltered pyramid. Sigma is in physical
// pixels; interpolation between mip levels keeps progressive masks smooth.
fn plico_backdrop_blur(uv: vec2<f32>, sigma: f32) -> vec4<f32> {
    let resolution = max(plico.resolution_time_scale.xy,vec2f(1.));
    let pixel = 0.5/resolution;
    if sigma <= 0.01 { return backdrop_at(clamp(uv,pixel,vec2f(1.)-pixel)); }
    let lod = clamp(log2(max(sigma,1.)),0.,plico_backdrop_mapping.max_lod.x);
    let lower = floor(lod);
    let width = exp2(lower);
    let variance = (mix(width*width,4.*width*width,fract(lod))-1.)/12.;
    let residual = sqrt(max(sigma*sigma-variance,0.));
    let spread = residual/resolution;
    var sum = vec4f(0.);
    var weights = 0.;
    for(var y=-2; y<=2; y++) {
        for(var x=-2; x<=2; x++) {
            let offset=vec2f(f32(x),f32(y));
            let weight=exp(-dot(offset,offset)*0.5);
            sum+=backdrop_mapped_at_lod(uv+offset*spread,lod)*weight;
            weights+=weight;
        }
    }
    return sum/weights;
}

/// The surface's own sample of its backdrop at uv, premultiplied.
fn plico_backdrop_at(uv: vec2<f32>) -> vec4<f32> {
    return backdrop_at(uv);
}
fn plico_backdrop_original_at(uv: vec2<f32>) -> vec4<f32> {
    if uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0 {
        return vec4<f32>(0.0);
    }
    return backdrop_original_mapped_at_lod(uv,0.);
}
"#;

const SHADER_SUFFIX: &str = r#"
@fragment
fn fs_main(input: PlicoVertexOutput) -> @location(0) vec4<f32> {
    return plico_effect(input.uv);
}
"#;

#[cfg(target_has_atomic = "64")]
static NEXT_EFFECT_ID: AtomicU64 = AtomicU64::new(1);
#[cfg(not(target_has_atomic = "64"))]
static NEXT_EFFECT_ID: std::sync::Mutex<u64> = std::sync::Mutex::new(1);

/// Stable identity for one shader surface.
///
/// The renderer uses this identity to retain its output texture across frames
/// and drops the texture after the widget no longer contributes paint.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ShaderEffectId(u64);

impl ShaderEffectId {
    /// Allocate a process-unique shader surface identity.
    pub fn new() -> Self {
        #[cfg(target_has_atomic = "64")]
        let id = NEXT_EFFECT_ID.fetch_add(1, Ordering::Relaxed);
        #[cfg(not(target_has_atomic = "64"))]
        let id = {
            let mut next_id = NEXT_EFFECT_ID.lock().unwrap();
            let id = *next_id;
            *next_id = next_id.checked_add(1).expect("shader effect IDs exhausted");
            id
        };
        Self(id)
    }
}

impl Default for ShaderEffectId {
    fn default() -> Self {
        Self::new()
    }
}

/// A validated WGSL function compiled under the Plico shader prelude.
///
/// New source defines `fn plico_effect(uv: vec2<f32>) -> vec4<f32>` and reads
/// `plico.resolution_time_scale` and the 256 scalar values in `plico.values`.
/// Surface outputs
/// use premultiplied RGBA, matching the shared texture compositing contract. Extra bind groups are deliberately rejected so renderer
/// resource ownership remains explicit.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum ShaderEffectInterface {
    PlicoEffect,
    CompleteModule,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct ParameterSlot {
    name: String,
    offset: usize,
    lanes: Option<usize>,
}

/// Validated WGSL source for a shader-layer effect.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ShaderEffectSource {
    wgsl: Arc<str>,
    interface: ShaderEffectInterface,
    parameters: Arc<[ParameterSlot]>,
    /// The effect reads its backdrop through `plico.backdrop_at` (mygo's
    /// scene.Effect.Backdrop). Hosts bind the region's rendered content.
    reads_backdrop: bool,
    // Validated finite sigma bits keep the retained source key Eq + Hash.
    prefilter_backdrop: Option<u32>,
    builtin: Option<plico::ShaderBuiltin>,
}

impl TryFrom<plico::ShaderAsset> for ShaderEffectSource {
    type Error = String;

    fn try_from(asset: plico::ShaderAsset) -> Result<Self, Self::Error> {
        let source = if asset.is_module() {
            Self::new_module(asset.source())
        } else {
            Self::with_backdrop(asset.source(), asset.reads_backdrop())
        }?;
        source
            .with_backdrop_prefilter(asset.backdrop_prefiltered())?
            .with_builtin(asset.builtin_kind())
    }
}

impl ShaderEffectSource {
    /// Attach framework-owned effect semantics to validated authored code.
    #[doc(hidden)]
    pub fn with_builtin(mut self, builtin: Option<plico::ShaderBuiltin>) -> Result<Self, String> {
        if builtin.is_some()
            && (!self.reads_backdrop || self.interface != ShaderEffectInterface::PlicoEffect)
        {
            return Err("builtin shader behavior requires a backdrop-reading plico_effect".into());
        }
        if builtin == Some(plico::ShaderBuiltin::LiquidGlass) {
            // Verify the embedded source without allocating another shader.
            let rest = effect_parts(LIQUID_GLASS_WGSL, true)
                .into_iter()
                .try_fold(self.wgsl.as_ref(), |rest, part| rest.strip_prefix(part));
            if rest != Some("") {
                return Err("LiquidGlass builtin behavior requires Plico's embedded source".into());
            }
        }
        self.builtin = builtin;
        Ok(self)
    }
    /// Request transient area-prefiltered backdrop levels from compatible hosts.
    pub fn with_backdrop_prefilter(mut self, max_sigma: Option<f32>) -> Result<Self, String> {
        if max_sigma.is_some_and(|sigma| {
            !self.reads_backdrop || !sigma.is_finite() || !(0. ..=128.).contains(&sigma)
        }) {
            return Err(
                "backdrop prefilter requires a backdrop-reading effect and finite sigma in 0..=128"
                    .into(),
            );
        }
        self.prefilter_backdrop = max_sigma.map(|sigma| sigma.max(0.).to_bits());
        Ok(self)
    }
    /// Validate and retain a custom WGSL effect function.
    /// `plico_capsule_coverage(p, size)` returns pixel coverage in 0..1.
    /// Both arguments are vec2f in physical pixels, measured from the top left.
    pub fn new(source: &str) -> Result<Self, String> {
        Self::with_backdrop(source, false)
    }

    /// Validate a `plico_effect` function that may call `plico.backdrop_at`
    /// to sample what is painted behind the surface (mygo's scene.Effect
    /// Backdrop). Hosts may track bounded input dependencies; unknown hosts
    /// retain conservative full damage.
    pub fn with_backdrop(source: &str, reads_backdrop: bool) -> Result<Self, String> {
        Self::check_source(source)?;
        // The Plico shader prelude supplies the vertex stage, the `plico`
        // uniform and the fragment entry point; authored sources define
        // `plico_effect` against it. Backdrop readers get the backdrop
        // texture and its sampling helpers in addition.
        Self::validated(
            effect_parts(source, reads_backdrop).concat(),
            ShaderEffectInterface::PlicoEffect,
            reads_backdrop,
        )
    }

    /// Validate a complete single-pass WGSL module.
    ///
    /// The module must expose `vs_main` and `fs_main`. Binding zero may contain
    /// an application-defined uniform struct backed by up to 256 f32 words.
    /// Scalars in nested arrays/structs, vectors and matrices must all be f32;
    /// explicit padding follows WGSL layout, not Rust struct layout.
    /// Plico overwrites floats 0, 1, and 2 with physical width, physical height,
    /// and native animation time. Textures and additional bindings remain
    /// unsupported so resource ownership stays inside the renderer. Vertex
    /// entry points must generate geometry without `@location` vertex inputs;
    /// the fullscreen pipeline does not supply vertex buffers. Fragment output
    /// must be a single `@location(0) vec4<f32>`, optionally wrapped in a struct.
    pub fn new_module(source: &str) -> Result<Self, String> {
        Self::check_source(source)?;
        Self::validated(
            source.to_owned(),
            ShaderEffectInterface::CompleteModule,
            false,
        )
    }

    fn check_source(source: &str) -> Result<(), String> {
        if source.trim().is_empty() {
            return Err("shader source must not be empty".into());
        }
        if source.len() > MAX_SOURCE_BYTES {
            return Err(format!(
                "shader source exceeds the {MAX_SOURCE_BYTES}-byte limit"
            ));
        }
        Ok(())
    }

    fn validated(
        complete: String,
        interface: ShaderEffectInterface,
        reads_backdrop: bool,
    ) -> Result<Self, String> {
        let module = naga::front::wgsl::parse_str(&complete)
            .map_err(|error| error.emit_to_string(&complete))?;
        Validator::new(ValidationFlags::all(), Capabilities::default())
            .validate(&module)
            .map_err(|error| format!("invalid shader interface: {error}"))?;
        let mut parameters = Vec::new();
        for (_, variable) in module.global_variables.iter() {
            if reads_backdrop
                && variable.space == naga::AddressSpace::Uniform
                && variable.name.as_deref() == Some("plico_backdrop_mapping")
                && variable
                    .binding
                    .as_ref()
                    .is_some_and(|b| b.group == 1 && b.binding == 2)
                && matches!(
                    &module.types[variable.ty].inner,
                    naga::TypeInner::Struct { span: 32, .. }
                )
            {
                continue;
            }
            // Only the texture/sampler owned by the generated backdrop prelude
            // are allowed outside the uniform group. Arbitrary user bindings
            // remain rejected, including for complete shader modules.
            if reads_backdrop
                && variable.space == naga::AddressSpace::Handle
                && variable.binding.as_ref().is_some_and(|binding| {
                    binding.group == 1
                        && matches!(
                            (
                                binding.binding,
                                variable.name.as_deref(),
                                &module.types[variable.ty].inner,
                            ),
                            (
                                0,
                                Some("plico_backdrop"),
                                naga::TypeInner::Image {
                                    dim: naga::ImageDimension::D2,
                                    arrayed: false,
                                    class: naga::ImageClass::Sampled {
                                        kind: naga::ScalarKind::Float,
                                        multi: false,
                                    },
                                },
                            ) | (
                                1,
                                Some("plico_backdrop_sampler"),
                                naga::TypeInner::Sampler { comparison: false },
                            ) | (
                                3,
                                Some("plico_backdrop_original"),
                                naga::TypeInner::Image {
                                    dim: naga::ImageDimension::D2,
                                    arrayed: false,
                                    class: naga::ImageClass::Sampled {
                                        kind: naga::ScalarKind::Float,
                                        multi: false,
                                    },
                                },
                            )
                        )
                })
            {
                continue;
            }
            if let Some(binding) = &variable.binding
                && (binding.group != 0 || binding.binding != 0)
            {
                return Err(format!(
                    "custom shader binding @group({}) @binding({}) is unsupported; use the f32 uniform parameter buffer",
                    binding.group, binding.binding
                ));
            }
            if variable.binding.is_some() && variable.space != naga::AddressSpace::Uniform {
                return Err("custom shader @group(0) @binding(0) must be a uniform buffer".into());
            }
            if variable.binding.is_some() {
                validate_float_uniform(&module, variable.ty)?;
                if interface == ShaderEffectInterface::CompleteModule
                    && let naga::TypeInner::Struct { members, .. } =
                        &module.types[variable.ty].inner
                {
                    for member in members {
                        if let Some(name) = &member.name {
                            let lanes = match module.types[member.ty].inner {
                                naga::TypeInner::Scalar(_) => Some(1),
                                naga::TypeInner::Vector { size, .. } => Some(size as usize),
                                _ => None,
                            };
                            parameters.push(ParameterSlot {
                                name: name.clone(),
                                offset: member.offset as usize / 4,
                                lanes,
                            });
                        }
                    }
                }
                let size = module.types[variable.ty].inner.size(module.to_ctx()) as usize;
                let capacity = UNIFORM_FLOAT_COUNT * size_of::<f32>();
                if size > capacity {
                    return Err(format!(
                        "custom shader uniform buffer uses {size} bytes; Plico provides {capacity}"
                    ));
                }
            }
        }
        if interface == ShaderEffectInterface::CompleteModule {
            for (entry, stage) in [
                ("vs_main", naga::ShaderStage::Vertex),
                ("fs_main", naga::ShaderStage::Fragment),
            ] {
                if !module
                    .entry_points
                    .iter()
                    .any(|point| point.name == entry && point.stage == stage)
                {
                    return Err(format!("complete shader module must define {entry}"));
                }
            }
        }
        // The fullscreen effect pipeline supplies vertex indices, not vertex buffers.
        // Inspect struct members too: WGSL permits entry-point inputs in either form.
        fn has_vertex_location(
            module: &naga::Module,
            ty: naga::Handle<naga::Type>,
            binding: Option<&naga::Binding>,
        ) -> bool {
            if matches!(binding, Some(naga::Binding::Location { .. })) {
                return true;
            }
            if let naga::TypeInner::Struct { members, .. } = &module.types[ty].inner {
                return members
                    .iter()
                    .any(|member| has_vertex_location(module, member.ty, member.binding.as_ref()));
            }
            false
        }
        fn is_rgba_output(
            module: &naga::Module,
            ty: naga::Handle<naga::Type>,
            binding: Option<&naga::Binding>,
        ) -> bool {
            match (&module.types[ty].inner, binding) {
                (
                    naga::TypeInner::Vector {
                        size: naga::VectorSize::Quad,
                        scalar:
                            naga::Scalar {
                                kind: naga::ScalarKind::Float,
                                width: 4,
                            },
                    },
                    Some(naga::Binding::Location {
                        location: 0,
                        blend_src: None,
                        ..
                    }),
                ) => true,
                (naga::TypeInner::Struct { members, .. }, None) if members.len() == 1 => {
                    let member = &members[0];
                    is_rgba_output(module, member.ty, member.binding.as_ref())
                }
                _ => false,
            }
        }
        for entry in &module.entry_points {
            if entry.stage == naga::ShaderStage::Vertex
                && entry.name == "vs_main"
                && entry.function.arguments.iter().any(|argument| {
                    has_vertex_location(&module, argument.ty, argument.binding.as_ref())
                })
            {
                return Err(
                    "custom shader vertex @location inputs are unsupported; use @builtin(vertex_index) without vertex buffers"
                        .into(),
                );
            }
            if entry.stage == naga::ShaderStage::Fragment
                && entry.name == "fs_main"
                && !entry.function.result.as_ref().is_some_and(|result| {
                    is_rgba_output(&module, result.ty, result.binding.as_ref())
                })
            {
                return Err(
                    "custom shader fragment output must be one @location(0) vec4<f32>; additional color, depth, and sample-mask outputs are unsupported"
                        .into(),
                );
            }
        }
        Ok(Self {
            wgsl: complete.into(),
            interface,
            parameters: parameters.into(),
            reads_backdrop,
            prefilter_backdrop: None,
            builtin: None,
        })
    }

    /// Pack named top-level f32/vector fields using validated WGSL byte offsets.
    /// Width/height/time are host-owned. Arrays, matrices and nested structs may
    /// still use raw values(), but are not named-parameter targets yet.
    pub fn encode_parameters(
        &self,
        parameters: &[(String, plico::ShaderValue)],
    ) -> Result<Vec<f32>, String> {
        if parameters.is_empty() {
            return Ok(Vec::new());
        }
        if self.interface != ShaderEffectInterface::CompleteModule || self.parameters.is_empty() {
            return Err("named shader parameters require a complete module with a uniform struct at @group(0) @binding(0)".into());
        }
        if parameters.len() > PARAMETER_COUNT {
            return Err("too many named shader parameters".into());
        }
        let mut values = Vec::new();
        let mut written = vec![false; self.parameters.len()];
        for (name, value) in parameters {
            if name.is_empty() || name.len() > 1024 {
                return Err("invalid named shader parameter name".into());
            }
            let index = self
                .parameters
                .iter()
                .position(|slot| slot.name == *name)
                .ok_or_else(|| format!("unknown shader uniform field {name:?}"))?;
            let slot = &self.parameters[index];
            if std::mem::replace(&mut written[index], true) {
                return Err(format!("duplicate shader parameter {name:?}"));
            }
            if slot.offset < 3 {
                return Err(format!(
                    "shader uniform field {name:?} overlaps host-owned width/height/time"
                ));
            }
            let lanes = slot.lanes.ok_or_else(|| format!("named shader field {name:?} must be f32 or a float vector; use values() for structured fields"))?;
            let data = value.components();
            if data.len() != lanes {
                return Err(format!(
                    "shader uniform field {name:?} expects {lanes} float components, received {}",
                    data.len()
                ));
            }
            if data.iter().any(|v| !v.is_finite()) {
                return Err(format!(
                    "shader uniform field {name:?} contains a nonfinite value"
                ));
            }
            let end = slot.offset + lanes;
            if end > PARAMETER_COUNT {
                return Err(format!(
                    "shader uniform field {name:?} exceeds the parameter buffer"
                ));
            }
            values.resize(values.len().max(end), 0.);
            values[slot.offset..end].copy_from_slice(data);
        }
        Ok(values)
    }

    #[doc(hidden)]
    pub fn wgsl(&self) -> &Arc<str> {
        &self.wgsl
    }

    fn interface(&self) -> ShaderEffectInterface {
        self.interface
    }
}

/// One resolved custom-shader draw retained in the shared paint stream.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderEffect {
    pub(crate) id: ShaderEffectId,
    pub(crate) source: ShaderEffectSource,
    pub(crate) time: f32,
    pub(crate) values: Arc<[f32]>,
    pub(crate) physical_size: [u16; 2],
    pub(crate) logical_size: [f32; 2],
    pub(crate) device_scale: f32,
}

/// MyGO-style fixed backdrop Gaussian resolved for one effect surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropGaussian {
    /// Requested standard deviation in physical pixels.
    pub sigma: f32,
    /// Area-reduction factor before the separable Gaussian (1, 2, 4, or 8).
    pub down: u32,
    /// Gaussian standard deviation in reduced texels.
    pub reduced_sigma: f32,
    /// Three-sigma kernel radius in reduced texels.
    pub radius: u32,
    /// Required source reach around the output in physical pixels.
    pub reach: f32,
}

impl ShaderEffect {
    /// Resolve a shader in local coordinates without creating a text context or a subscene.
    /// The physical size rounds outwards. Non-finite parameters become zero.
    pub fn new(
        id: ShaderEffectId,
        source: ShaderEffectSource,
        logical_size: [f32; 2],
        device_scale: f64,
        time: f32,
        values: Arc<[f32]>,
    ) -> Self {
        let device_scale = device_scale.max(f64::EPSILON);
        let values = if values.iter().all(|value| value.is_finite()) {
            values
        } else {
            values
                .iter()
                .map(|value| if value.is_finite() { *value } else { 0.0 })
                .collect()
        };
        Self {
            id,
            source,
            time: if time.is_finite() { time } else { 0. },
            values,
            physical_size: logical_size.map(|logical| {
                (f64::from(logical) * device_scale)
                    .ceil()
                    .clamp(1., f64::from(u16::MAX)) as u16
            }),
            logical_size,
            device_scale: device_scale as f32,
        }
    }

    /// Local bounds shared by backdrop reads and the visible shader output.
    pub fn logical_rect(&self) -> kurbo::Rect {
        let [width, height] = self.logical_size;
        kurbo::Rect::new(0., 0., width.into(), height.into())
    }

    /// Stable surface identity used by renderer backends for retained output.
    #[doc(hidden)]
    pub fn id(&self) -> ShaderEffectId {
        self.id
    }

    /// Validated source consumed by renderer backends.
    #[doc(hidden)]
    pub fn source(&self) -> &ShaderEffectSource {
        &self.source
    }

    /// Backend uniform payload with host-owned dimensions and time injected.
    #[doc(hidden)]
    pub fn uniform_words(&self) -> [f32; UNIFORM_FLOAT_COUNT] {
        let mut uniforms = [0.0; UNIFORM_FLOAT_COUNT];
        match self.source.interface() {
            ShaderEffectInterface::PlicoEffect => {
                let count = self.values.len().min(PARAMETER_COUNT);
                uniforms[4..4 + count].copy_from_slice(&self.values[..count]);
                uniforms[3] = self.device_scale;
                if self.source.builtin == Some(plico::ShaderBuiltin::LiquidGlass) {
                    uniforms[4 + 20] = self.liquid_glass_sigma_logical();
                }
            }
            ShaderEffectInterface::CompleteModule => {
                let count = self.values.len().min(PARAMETER_COUNT);
                uniforms[..count].copy_from_slice(&self.values[..count]);
            }
        }
        uniforms[0] = f32::from(self.physical_size[0]);
        uniforms[1] = f32::from(self.physical_size[1]);
        if self.source.builtin == Some(plico::ShaderBuiltin::LiquidGlass) {
            // Backdrop UVs span the actual pane. A rounded-up texture extent would
            // turn an exact half-height radius into a smaller, non-capsule corner.
            uniforms[0] = self.logical_size[0] * self.device_scale;
            uniforms[1] = self.logical_size[1] * self.device_scale;
        }
        uniforms[2] = self.time;
        uniforms
    }

    plico::field_getters! {
        (&self);
        /// Whether the effect reads its backdrop (mygo's scene.Effect.Backdrop).
        reads_backdrop: bool => self.source.reads_backdrop,
        /// Maximum logical-pixel sigma requested for area-prefiltered backdrop levels.
        prefilter_backdrop: Option<f32> => self.source.prefilter_backdrop.map(f32::from_bits),
    }
    /// Whether the validated builtin selects the regular material.
    #[doc(hidden)]
    pub fn is_regular_glass(&self) -> bool {
        self.source.builtin == Some(plico::ShaderBuiltin::LiquidGlass)
            && self.values.get(13) == Some(&1.)
    }

    /// Fixed physical Gaussian sigma for a framework-owned backdrop effect.
    pub fn backdrop_gaussian(&self) -> Option<f32> {
        (self.source.builtin == Some(plico::ShaderBuiltin::LiquidGlass))
            .then(|| self.liquid_glass_sigma_logical() * self.device_scale)
    }

    /// Resolve the fixed Gaussian exactly as MyGO's `BackdropOf` does.
    pub fn backdrop_gaussian_plan(&self) -> Option<BackdropGaussian> {
        let sigma = self.backdrop_gaussian()?.max(0.);
        let mut down = 1_u32;
        while down < 8 && sigma / (2 * down) as f32 >= 2. {
            down *= 2;
        }
        let reduced_sigma = if sigma == 0. {
            0.
        } else {
            (sigma.mul_add(sigma, -((down * down) as f32) / 12.).max(0.)).sqrt() / down as f32
        };
        let radius = (3. * reduced_sigma).ceil() as u32;
        let mut reach = (radius * down + down) as f32;
        if self.values.get(13) == Some(&8.) {
            reach = reach.max((180. * self.device_scale).ceil());
        }
        Some(BackdropGaussian {
            sigma,
            down,
            reduced_sigma,
            radius,
            reach,
        })
    }

    fn liquid_glass_sigma_logical(&self) -> f32 {
        let value =
            |index: usize, fallback: f32| self.values.get(index).copied().unwrap_or(fallback);
        let frost = value(1, 0.42).clamp(0., 1.);
        let style = value(13, 0.);
        let clarity = value(14, 0.).clamp(0., 1.);
        let pressed = value(17, 0.).clamp(0., 1.);
        let inset_x = value(18, 0.) - 1.1 * pressed;
        let inset_y = value(19, 0.) - 0.45 * pressed;
        let short_side = (self.logical_size[0] - 2. * inset_x)
            .min(self.logical_size[1] - 2. * inset_y)
            .max(0.);
        if style == 8. {
            // Keep the frosted face soft while the rim reads the original.
            return 6.;
        }
        if (4.5..5.5).contains(&style) || value(39, 0.).abs() > 0.5 {
            return 5.;
        }
        if style > 3.5 {
            return 0.;
        }
        if style > 1.5 {
            return frost / 0.42;
        }
        if style <= 0.5 {
            return 0.6 + frost * 5.;
        }
        let pane = smoothstep(100., 200., short_side);
        let cap = mix(10., glass_parameter(10., 5., 2., clarity), pane);
        (short_side.mul_add(0.035, 0.).max(1.).min(cap)) * frost / 0.42
    }
    plico::field_getters! {
        (&self);
        /// Injected animation time in seconds.
        time: f32,
        /// Application scalar parameters, packed into float4 values.
        values: &[f32] => &self.values,
        /// Device pixels per logical pixel.
        device_scale: f32,
        /// Output texture dimensions in physical pixels.
        physical_size: [u16; 2],
        /// Destination dimensions in logical pixels.
        logical_size: [f32; 2],
    }
}

/// Built-in Liquid Glass effect body from Plico's single framework asset.
/// Requires backdrop input; see docs/liquid-glass.md for uniform slots.
pub const LIQUID_GLASS_WGSL: &str = plico::materials::liquid_glass_shader().source();

/// Progressive backdrop blur body shared with the managed SDK.
pub const BACKDROP_BLUR_WGSL: &str = plico::materials::backdrop_blur_shader().source();

#[cfg(test)]
mod tests {
    #[test]
    fn built_in_backdrop_sources_validate_without_a_gpu() {
        ShaderEffectSource::with_backdrop(LIQUID_GLASS_WGSL, true).unwrap();
        ShaderEffectSource::with_backdrop(BACKDROP_BLUR_WGSL, true).unwrap();
    }

    use super::*;

    #[test]
    fn local_effects_round_outwards_and_sanitize_parameters_before_drawing() {
        let source =
            ShaderEffectSource::new("fn plico_effect(uv: vec2f) -> vec4f { return vec4f(1.); }")
                .unwrap();
        let id = ShaderEffectId::new();
        let effect = ShaderEffect::new(
            id,
            source.clone(),
            [10.5, 0.5],
            1.25,
            f32::INFINITY,
            [3., f32::NAN].into(),
        );
        assert_eq!(effect.id, id);
        assert_eq!(effect.physical_size, [14, 1]);
        assert_eq!(effect.time, 0.);
        assert_eq!(&*effect.values, &[3., 0.]);
        let mut scene = crate::Scene::from(effect);
        assert_eq!(scene.commands.len(), 1);
        let empty = ShaderEffect::new(id, source, [0., 10.], 1., 0., [].into());
        scene.draw_shader_effect(empty, kurbo::Affine::IDENTITY);
        assert_eq!(scene.commands.len(), 1);
    }

    #[test]
    fn backdrop_prelude_accepts_the_public_sampling_helper() {
        let body = "fn plico_effect(uv: vec2<f32>) -> vec4<f32> { return plico_backdrop_at(uv); }";
        ShaderEffectSource::with_backdrop(body, true).unwrap();
        assert!(ShaderEffectSource::new(body).is_err());
        let source = ShaderEffectSource::with_backdrop(body, true).unwrap();
        assert!(source.clone().with_backdrop_prefilter(Some(8.)).is_ok());
        for sigma in [-1., f32::NAN, f32::INFINITY, 129.] {
            assert!(source.clone().with_backdrop_prefilter(Some(sigma)).is_err());
        }
        assert!(
            ShaderEffectSource::new("fn plico_effect(_uv:vec2f)->vec4f { return vec4f(1.); }")
                .unwrap()
                .with_backdrop_prefilter(Some(8.))
                .is_err()
        );
    }

    #[test]
    fn effect_parameters_preserve_header_and_clear_unused_lanes() {
        let source = ShaderEffectSource::new(
            "fn plico_effect(uv: vec2f) -> vec4f { return vec4f(plico.values[63]); }",
        )
        .unwrap();
        let values: Vec<f32> = (0..PARAMETER_COUNT).map(|i| i as f32 + 0.25).collect();
        let mut effect = ShaderEffect::new(
            ShaderEffectId::new(),
            source,
            [320., 180.],
            2.,
            3.5,
            values.clone().into(),
        );
        let uniforms = effect.uniform_words();
        assert_eq!(&uniforms[..4], &[640., 360., 3.5, 2.]);
        assert_eq!(&uniforms[4..], values.as_slice());

        // Reusing a surface with fewer parameters must not expose old values.
        effect.values = Arc::from([0.75]);
        let uniforms = effect.uniform_words();
        assert_eq!(uniforms[4], 0.75);
        assert!(uniforms[5..].iter().all(|value| *value == 0.));
        assert_eq!(&uniforms[..4], &[640., 360., 3.5, 2.]);
    }

    #[test]
    fn validates_the_public_effect_function_contract() {
        ShaderEffectSource::new(
            "fn plico_effect(uv: vec2<f32>) -> vec4<f32> { return vec4<f32>(uv, 0.0, 1.0); }",
        )
        .unwrap();
        assert!(ShaderEffectSource::new("fn nope() {}").is_err());
        assert!(ShaderEffectSource::new("").is_err());
    }

    #[test]
    fn rejects_resources_outside_the_uniform_contract() {
        let error = ShaderEffectSource::new(
            "@group(1) @binding(0) var image: texture_2d<f32>;\nfn plico_effect(uv: vec2<f32>) -> vec4<f32> { return textureLoad(image, vec2<i32>(uv), 0); }",
        )
        .unwrap_err();
        assert!(error.contains("@group(1) @binding(0)"), "{error}");
        let error = ShaderEffectSource::new_module(
            r#"
@group(0) @binding(0) var image: texture_2d<f32>;
@vertex fn vs_main() -> @builtin(position) vec4<f32> { return vec4(0.0); }
@fragment fn fs_main() -> @location(0) vec4<f32> { return textureLoad(image, vec2<i32>(0), 0); }
"#,
        )
        .unwrap_err();
        assert!(error.contains("must be a uniform buffer"), "{error}");
    }

    #[test]
    fn validates_complete_single_pass_modules() {
        let source = r#"
struct Uniforms { size: vec2<f32>, time: f32, speed: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let points = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(points[i], 0.0, 1.0);
}
@fragment fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4(p.xy / u.size, u.time * u.speed, 1.0);
}
"#;
        assert!(ShaderEffectSource::new_module(source).is_ok());
        assert!(ShaderEffectSource::new_module("fn nope() {}").is_err());
    }

    #[test]
    fn rejects_vertex_buffers_before_pipeline_creation() {
        for (declaration, argument, position) in [
            ("", "@location(0) position: vec2<f32>", "position"),
            (
                "struct Input { @location(0) position: vec2<f32> };",
                "input: Input",
                "input.position",
            ),
        ] {
            let source = format!(
                "{declaration}
@vertex fn vs_main({argument}) -> @builtin(position) vec4<f32> {{
    return vec4({position}, 0.0, 1.0);
}}
@fragment fn fs_main() -> @location(0) vec4<f32> {{ return vec4(1.0); }}"
            );
            let error = ShaderEffectSource::new_module(&source).unwrap_err();
            assert!(error.contains("vertex @location inputs"), "{error}");
        }
    }

    #[test]
    fn validates_fragment_output_against_the_single_rgba_target() {
        let vertex = "@vertex fn vs_main() -> @builtin(position) vec4<f32> { return vec4(0.0); }";
        for fragment in [
            "@fragment fn fs_main() -> @location(1) vec4<f32> { return vec4(1.0); }",
            "@fragment fn fs_main() -> @location(0) vec4<u32> { return vec4(1u); }",
            "@fragment fn fs_main() -> @builtin(frag_depth) f32 { return 0.5; }",
            "struct Output { @location(0) color: vec4<f32>, @location(1) other: vec4<f32> }; @fragment fn fs_main() -> Output { return Output(vec4(1.0), vec4(0.0)); }",
        ] {
            let error =
                ShaderEffectSource::new_module(&format!("{vertex}\n{fragment}")).unwrap_err();
            assert!(error.contains("fragment output must be"), "{error}");
        }
        let fragment = "struct Output { @location(0) color: vec4<f32> }; @fragment fn fs_main() -> Output { return Output(vec4(1.0)); }";
        ShaderEffectSource::new_module(&format!("{vertex}\n{fragment}")).unwrap();
    }

    #[test]
    fn uniform_transport_rejects_integer_members_and_accepts_float_layouts() {
        let module = |payload: &str| {
            format!(
                r#"
struct Inner {{ value: vec4<i32> }};
struct FloatInner {{ value: vec4f }};
struct Uniforms {{ header: vec4f, payload: {payload} }};
@group(0) @binding(0) var<uniform> u: Uniforms;
@vertex fn vs_main() -> @builtin(position) vec4f {{ return vec4f(0.); }}
@fragment fn fs_main() -> @location(0) vec4f {{ return vec4f(1.); }}
"#
            )
        };
        for payload in [
            "i32",
            "u32",
            "vec2u",
            "vec4<i32>",
            "array<vec4u, 2>",
            "Inner",
        ] {
            let error = ShaderEffectSource::new_module(&module(payload)).unwrap_err();
            assert!(error.contains("only f32"), "{payload}: {error}");
        }
        for payload in [
            "f32",
            "vec2f",
            "vec3f",
            "mat3x3f",
            "array<vec4f, 3>",
            "FloatInner",
            "array<FloatInner, 2>",
        ] {
            ShaderEffectSource::new_module(&module(payload))
                .unwrap_or_else(|error| panic!("{payload}: {error}"));
        }
    }

    #[test]
    fn named_parameters_follow_wgsl_vector_padding_and_reject_invalid_writes() {
        let source = ShaderEffectSource::new_module(
            r#"
struct U { size: vec2f, time: f32, progress: f32, color: vec3f, alpha: f32, matrix: mat4x4f };
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs_main() -> @builtin(position) vec4f { return vec4f(0.); }
@fragment fn fs_main() -> @location(0) vec4f { return vec4f(1.); }
"#,
        )
        .unwrap();
        let values = source
            .encode_parameters(&[
                ("alpha".into(), 0.5.into()),
                ("color".into(), [0.1, 0.2, 0.3].into()),
                ("progress".into(), 0.75.into()),
            ])
            .unwrap();
        assert_eq!(values, vec![0., 0., 0., 0.75, 0.1, 0.2, 0.3, 0.5]);
        for (name, value, message) in [
            ("missing", 1f32.into(), "unknown"),
            ("size", [1., 2.].into(), "host-owned"),
            ("color", [1., 2.].into(), "expects 3"),
            ("matrix", [1., 2., 3., 4.].into(), "structured"),
            ("progress", f32::NAN.into(), "nonfinite"),
        ] {
            assert!(
                source
                    .encode_parameters(&[(name.into(), value)])
                    .unwrap_err()
                    .contains(message)
            );
        }
        assert!(
            source
                .encode_parameters(&[("alpha".into(), 0.5.into()), ("alpha".into(), 1f32.into())])
                .unwrap_err()
                .contains("duplicate")
        );
    }

    #[test]
    fn complete_modules_receive_geometry_time_and_authored_uniforms() {
        let source = ShaderEffectSource::new_module(
            r#"
struct Uniforms { size: vec2<f32>, time: f32, speed: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let points = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(points[i], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4(u.speed); }
"#,
        )
        .unwrap();
        let values: Arc<[f32]> = [0.0, 0.0, 0.0, 0.75].into();
        let effect =
            ShaderEffect::new(ShaderEffectId::new(), source, [320., 180.], 2., 2.5, values);
        let uniforms = effect.uniform_words();
        assert_eq!(&uniforms[..4], &[640.0, 360.0, 2.5, 0.75]);
    }

    #[test]
    fn liquid_glass_resolves_one_mygo_style_sigma_per_surface() {
        let source = ShaderEffectSource::with_backdrop(LIQUID_GLASS_WGSL, true)
            .unwrap()
            .with_builtin(Some(plico::ShaderBuiltin::LiquidGlass))
            .unwrap();
        let effect = |size: [f32; 2], frost: f32, style: f32, clarity: f32| {
            let mut values = vec![0.; 20];
            values[1] = frost;
            values[13] = style;
            values[14] = clarity;
            ShaderEffect::new(
                ShaderEffectId::new(),
                source.clone(),
                size,
                2.,
                0.,
                values.into(),
            )
        };
        let custom = effect([80., 36.], 0.5, 0., 0.);
        assert!((custom.backdrop_gaussian().unwrap() - 6.2).abs() < 1e-5);
        let control = effect([120., 36.], 0.42, 1., 0.5);
        assert!((control.backdrop_gaussian().unwrap() - 2.52).abs() < 1e-5);
        let pane = effect([400., 300.], 0.42, 1., 0.5);
        assert!((pane.backdrop_gaussian().unwrap() - 10.).abs() < 1e-5);
        let plan = pane.backdrop_gaussian_plan().unwrap();
        assert_eq!(plan.down, 4);
        assert_eq!(plan.radius, 8);
        assert_eq!(plan.reach, 36.);
        let clear = effect([400., 300.], 0.42, 2., 0.);
        assert!((clear.backdrop_gaussian().unwrap() - 2.).abs() < 1e-5);
        assert_eq!(pane.uniform_words()[4 + 20], 5.);

        let custom_source = ShaderEffectSource::with_backdrop(
            "fn plico_effect(uv:vec2f)->vec4f{return plico_backdrop_at(uv);}",
            true,
        )
        .unwrap();
        assert!(
            custom_source
                .with_builtin(Some(plico::ShaderBuiltin::LiquidGlass))
                .is_err()
        );
    }
}
