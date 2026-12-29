//! Copy and map row-aligned RGBA8 data for offscreen rendering and recording.
use crate::{Error, Result, texture};

#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub size: [u32; 2],
    pitch: u32,
}

impl Layout {
    pub fn rgba(size: [u32; 2]) -> Self {
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        Self {
            size,
            pitch: (size[0] * 4).div_ceil(alignment) * alignment,
        }
    }

    pub fn bytes(self) -> u64 {
        u64::from(self.pitch) * u64::from(self.size[1])
    }

    pub fn allocate(self, device: &wgpu::Device, label: &str) -> wgpu::Buffer {
        crate::bindings::readback_buffer(device, Some(label), self.bytes())
    }

    pub fn copy(
        self,
        encoder: &mut wgpu::CommandEncoder,
        source: wgpu::TexelCopyTextureInfo<'_>,
        buffer: &wgpu::Buffer,
    ) {
        encoder.copy_texture_to_buffer(
            source,
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: texture::row_layout(self.pitch, Some(self.size[1])),
            },
            texture::extent_2d(self.size),
        );
    }

    pub fn map(
        self,
        buffer: &wgpu::Buffer,
    ) -> std::sync::mpsc::Receiver<std::result::Result<(), wgpu::BufferAsyncError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        buffer
            .slice(..self.bytes())
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        rx
    }

    #[cfg(test)]
    #[track_caller]
    pub fn read_sync(self, device: &wgpu::Device, buffer: &wgpu::Buffer) -> Vec<u8> {
        let mapped = self.map(buffer);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        mapped.recv().unwrap().unwrap();
        self.pixels(buffer).unwrap()
    }

    pub fn pixels(self, buffer: &wgpu::Buffer) -> Result<Vec<u8>> {
        let [width, height] = self.size;
        let data = buffer
            .slice(..self.bytes())
            .get_mapped_range()
            .map_err(failed)?;
        let row_bytes = width as usize * 4;
        let mut pixels = Vec::with_capacity(row_bytes * height as usize);
        for row in data.chunks_exact(self.pitch as usize) {
            pixels.extend_from_slice(&row[..row_bytes]);
        }
        drop(data);
        buffer.unmap();
        Ok(pixels)
    }
}

pub(crate) fn failed(error: impl ToString) -> Error {
    Error::Readback {
        message: error.to_string(),
    }
}
