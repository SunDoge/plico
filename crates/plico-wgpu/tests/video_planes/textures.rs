use wgpu::{Device, Extent3d, Queue, Texture, TextureFormat, TextureUsages};

pub(super) struct Plane {
    pub(super) texture: Texture,
    row_bytes: u32,
}

impl Plane {
    pub(super) fn new(
        device: &Device,
        size: [u32; 2],
        format: TextureFormat,
        channels: u32,
    ) -> Self {
        let texture = texture(
            device,
            size,
            format,
            TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
        );
        Self {
            texture,
            row_bytes: size[0] * channels,
        }
    }

    pub(super) fn upload(&self, queue: &Queue, pixels: &[u8]) {
        queue.write_texture(
            self.texture.as_image_copy(),
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.row_bytes),
                rows_per_image: Some(self.texture.height()),
            },
            self.texture.size(),
        );
    }
}

pub(super) fn texture(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Video plane experiment"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format,
        usage,
        view_formats: &[],
    })
}
