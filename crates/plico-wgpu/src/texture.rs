use crate::bindings;

// Keep a bounded margin during interactive growth. Shrink when excess
// exceeds 25% or 576 px. Avoid a timer-driven allocation after every pause.
pub(crate) fn buffer_dimension(active: u32, previous: u32, limit: u32) -> u32 {
    if active > previous {
        active
            .saturating_add((active / 5).min(448))
            .min(limit)
            .max(active)
    } else if previous - active <= (active / 4).min(576) {
        previous
    } else {
        active
    }
}

pub const fn extent_2d([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// Describe a texture transfer starting at byte zero of the supplied buffer or slice.
/// The byte stride includes row padding. A single image can omit the layer stride.
pub const fn row_layout(
    bytes_per_row: u32,
    rows_per_image: Option<u32>,
) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes_per_row),
        rows_per_image,
    }
}

/// Address a texel or array layer of the base mip.
pub(crate) fn copy_at(
    texture: &wgpu::Texture,
    [x, y, z]: [u32; 3],
) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        origin: wgpu::Origin3d { x, y, z },
        ..texture.as_image_copy()
    }
}

/// Upload a tightly packed image to the base level of a 2D color texture.
pub fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, pixels: &[u8]) {
    upload_level(queue, texture, 0, 0, pixels);
}

/// Upload one full, uncompressed mip of one layer. The texture determines
/// the pixel format and dimensions, including the rounding of odd mip sizes.
/// Use `Queue::write_texture` directly for partial updates, padded rows or
/// multi-plane textures that require an explicit aspect.
pub fn upload_level(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    level: u32,
    layer: u32,
    pixels: &[u8],
) {
    let format = texture.format();
    assert_eq!(
        format.block_dimensions(),
        (1, 1),
        "expected uncompressed pixels"
    );
    let bytes = format
        .block_copy_size(None)
        .expect("expected one color plane");
    let mut size = texture
        .size()
        .mip_level_size(level, wgpu::TextureDimension::D2);
    size.depth_or_array_layers = 1;
    let mut target = copy_at(texture, [0, 0, layer]);
    target.mip_level = level;
    queue.write_texture(target, pixels, row_layout(size.width * bytes, None), size);
}

/// Allocate a single-sampled 2D texture or array with its native view format.
#[inline]
pub fn create_2d(
    device: &wgpu::Device,
    label: Option<&str>,
    size: wgpu::Extent3d,
    mip_level_count: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&descriptor_2d(label, size, mip_level_count, format, usage))
}

/// Describe an owned or externally supplied single-sampled 2D texture or array.
pub fn descriptor_2d(
    label: Option<&str>,
    size: wgpu::Extent3d,
    mip_level_count: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label,
        size,
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        #[cfg(not(plico_wgpu_30))]
        texture_binding_view_dimension: None,
        format,
        usage,
        view_formats: &[],
    }
}

/// Mirror the public texture geometry when importing a native image.
/// HAL resource states depend on its producer and must be supplied separately.
#[cfg(not(any(target_arch = "wasm32", plico_wgpu_30)))]
pub fn hal_descriptor<'a>(
    source: &wgpu::TextureDescriptor<'a>,
    usage: wgpu::TextureUses,
) -> wgpu::hal::TextureDescriptor<'a> {
    wgpu::hal::TextureDescriptor {
        label: source.label,
        size: source.size,
        mip_level_count: source.mip_level_count,
        sample_count: source.sample_count,
        dimension: source.dimension,
        format: source.format,
        usage,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        texture_binding_view_dimension: source.texture_binding_view_dimension,
        view_formats: source.view_formats.to_vec(),
    }
}

/// Allocate a sampleable texture for repeated uploads from CPU memory.
pub fn sampled(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    single_level(
        device,
        label,
        size,
        format,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    )
}

/// Allocate a single color attachment for rendering without readback.
pub fn color_target(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    single_level(
        device,
        label,
        size,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
}

/// Allocate a named 2D texture without mipmaps or array layers.
pub fn single_level(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    create_2d(device, Some(label), extent_2d(size), 1, format, usage)
}

/// One atlas binding shared by every instance. A 1px dummy costs little when no
/// text is drawn. Replacing the binding does not require recompiling pipelines.
pub(crate) struct AtlasTexture {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    #[cfg(linux_text)]
    pub texture: wgpu::Texture,
}
impl AtlasTexture {
    pub fn binding_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        bindings::fragment_layout(
            device,
            "Plico glyph atlas layout",
            [bindings::FILTERABLE_2D, bindings::FILTERING_SAMPLER],
        )
    }

    pub fn new(device: &wgpu::Device, layout: wgpu::BindGroupLayout) -> Self {
        let (_texture, bind) = Self::allocate(device, &layout, [1, 1]);
        Self {
            layout,
            #[cfg(linux_text)]
            texture: _texture,
            bind,
        }
    }
    fn allocate(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size: [u32; 2],
    ) -> (wgpu::Texture, wgpu::BindGroup) {
        let texture = sampled(
            device,
            "Plico glyph atlas",
            size,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let view = texture.create_view(&Default::default());
        let sampler = bindings::bilinear_sampler(device, "glyph bilinear sampler");
        let bind = bindings::sampled_group(device, None, layout, &view, &sampler);
        (texture, bind)
    }
    #[cfg(linux_text)]
    pub fn ensure_size(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if [self.texture.width(), self.texture.height()] != size {
            let (texture, bind) = Self::allocate(device, &self.layout, size);
            self.texture = texture;
            self.bind = bind;
        }
    }
}
