use crate::target_fixture::texture_2d;
use wgpu::{Device, Queue, Texture, TextureFormat, TextureUsages};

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
            plico_wgpu::texture::row_layout(self.row_bytes, Some(self.texture.height())),
            self.texture.size(),
        );
    }
}

pub(super) fn texture(
    device: &Device,
    size: [u32; 2],
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    texture_2d(device, "Video plane test", size, format, usage)
}
