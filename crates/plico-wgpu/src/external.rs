//! Wgpu resources produced outside Plico's command encoder.

/// A texture allocated on the window renderer's device and updated by an
/// external producer such as libmpv.
pub struct ExternalTexture {
    texture: wgpu::Texture,
    size: [u32; 2],
}

impl ExternalTexture {
    /// Retain a sampleable 2D texture and its physical dimensions.
    pub fn new(texture: wgpu::Texture, size: [u32; 2]) -> Self {
        Self { texture, size }
    }

    /// Underlying texture for native interop.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Physical pixel dimensions.
    pub const fn size(&self) -> [u32; 2] {
        self.size
    }
}

/// Luma and chroma matrix for an NV12 source with nonlinear RGB output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YuvMatrix {
    Bt601,
    Bt709,
    Bt2020,
}

/// Location of chroma samples within each corresponding 2×2 luma block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChromaSiting {
    #[default]
    Centered,
    Left,
    TopLeft,
}

/// A sampleable opaque NV12 frame on the renderer's device.
/// Colorimetry specifies the matrix and code range, independent of HDR transfer.
pub struct ExternalNv12Texture {
    luma: wgpu::Texture,
    chroma: wgpu::Texture,
    matrix: YuvMatrix,
    full_range: bool,
    siting: ChromaSiting,
    binding: std::sync::OnceLock<wgpu::BindGroup>,
}

impl ExternalNv12Texture {
    /// Retain preallocated R8 luma and RG8 CbCr textures. The chroma plane
    /// uses ceil-half dimensions on both axes. Both require TEXTURE_BINDING.
    pub fn new(
        luma: wgpu::Texture,
        chroma: wgpu::Texture,
        matrix: YuvMatrix,
        full_range: bool,
        siting: ChromaSiting,
    ) -> crate::Result<Self> {
        let expected_chroma = [luma.width().div_ceil(2), luma.height().div_ceil(2)];
        let valid = |texture: &wgpu::Texture, format| {
            texture.format() == format
                && texture.dimension() == wgpu::TextureDimension::D2
                && texture.depth_or_array_layers() == 1
                && texture.sample_count() == 1
                && texture
                    .usage()
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING)
        };
        if !valid(&luma, wgpu::TextureFormat::R8Unorm)
            || !valid(&chroma, wgpu::TextureFormat::Rg8Unorm)
            || [chroma.width(), chroma.height()] != expected_chroma
        {
            return Err(crate::Error::InvalidInput {
                reason: "NV12 requires sampleable R8 luma and ceil-half RG8 chroma".into(),
            });
        }
        Ok(Self {
            luma,
            chroma,
            matrix,
            full_range,
            siting,
            binding: Default::default(),
        })
    }

    /// Physical luma dimensions.
    pub fn size(&self) -> [u32; 2] {
        [self.luma.width(), self.luma.height()]
    }

    pub(crate) fn shader_parameters(&self) -> ([f32; 4], [f32; 4]) {
        let [kr, kb] = match self.matrix {
            YuvMatrix::Bt601 => [0.299, 0.114],
            YuvMatrix::Bt709 => [0.2126, 0.0722],
            YuvMatrix::Bt2020 => [0.2627, 0.0593],
        };
        let [x, y] = match self.siting {
            ChromaSiting::Centered => [0., 0.],
            ChromaSiting::Left => [0.5, 0.],
            ChromaSiting::TopLeft => [0.5, 0.5],
        };
        ([kr, kb, f32::from(self.full_range), 0.], [x, y, 0., 0.])
    }

    pub(crate) fn binding(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        self.binding
            .get_or_init(|| {
                let luma = self.luma.create_view(&Default::default());
                let chroma = self.chroma.create_view(&Default::default());
                let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("Plico video bilinear sampler"),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    ..Default::default()
                });
                crate::bindings::group(
                    device,
                    Some("Plico video planes"),
                    layout,
                    [
                        wgpu::BindingResource::TextureView(&luma),
                        wgpu::BindingResource::Sampler(&sampler),
                        wgpu::BindingResource::TextureView(&chroma),
                    ],
                )
            })
            .clone()
    }
}

/// Resolve the physical size of the supported GPU payloads.
pub(crate) fn surface_size(surface: &plico_renderer::ExternalSurface) -> Option<[u32; 2]> {
    surface
        .downcast_ref::<ExternalTexture>()
        .map(ExternalTexture::size)
        .or_else(|| {
            surface
                .downcast_ref::<ExternalNv12Texture>()
                .map(ExternalNv12Texture::size)
        })
}
