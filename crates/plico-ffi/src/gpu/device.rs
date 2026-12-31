//! Device-local wgpu resources. Native windows opt into sharing their queue.
//! Offscreen programs use the same device for custom passes and scene rendering.
mod pipeline;

use super::{rgba_size, with_gpu};
use crate::{
    abi::{input, next_id, output},
    error::{Error, Result, argument, boundary, host},
};
use kurbo::{Affine, Size};
use plico_renderer::{ExternalSurface, Scene};
use plico_wgpu::{ExternalGpuContext, ExternalTexture, bindings, texture};
use std::{cell::Cell, collections::HashMap, sync::Arc};
use wgpu::{BufferUsages, TextureFormat, TextureUsages};

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

struct Texture {
    image: Arc<ExternalTexture>,
    view: wgpu::TextureView,
    revision: Cell<u64>,
}

enum Object {
    Buffer(wgpu::Buffer),
    Texture(Texture),
    Render(wgpu::RenderPipeline),
    Compute(wgpu::ComputePipeline),
    Bindings {
        pipeline: u64,
        group: wgpu::BindGroup,
        textures: Vec<u64>,
    },
}

pub(super) struct Device {
    gpu: ExternalGpuContext,
    sampler: wgpu::Sampler,
    objects: HashMap<u64, Object>,
}

impl Device {
    pub fn new(gpu: ExternalGpuContext) -> Self {
        let sampler = bindings::bilinear_sampler(&gpu.device, "Plico C sampler");
        Self {
            gpu,
            sampler,
            objects: HashMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    pub fn remove(&mut self, key: u64) -> bool {
        self.objects.remove(&key).is_some()
    }

    fn get(&self, id: u64) -> Result<&Object> {
        self.objects.get(&id).ok_or(Error::Closed)
    }

    fn texture(&self, id: u64) -> Result<&Texture> {
        match self.get(id)? {
            Object::Texture(texture) => Ok(texture),
            _ => Err(argument("expected a device texture")),
        }
    }

    fn buffer_region(&self, id: u64, offset: u64, len: usize) -> Result<&wgpu::Buffer> {
        let Object::Buffer(buffer) = self.get(id)? else {
            return Err(argument("expected a buffer"));
        };
        if !offset.is_multiple_of(4)
            || !len.is_multiple_of(4)
            || len == 0
            || offset
                .checked_add(len as u64)
                .is_none_or(|end| end > buffer.size())
        {
            return Err(argument(
                "expected a nonempty in-bounds buffer region aligned to four bytes",
            ));
        }
        Ok(buffer)
    }

    pub fn draw(&self, scene: &mut Scene, id: u64, origin: Affine, size: Size) -> Result<()> {
        let texture = self.texture(id)?;
        let [w, h] = texture.image.size();
        let transform = origin
            * Affine::scale_non_uniform(size.width / f64::from(w), size.height / f64::from(h));
        let surface = ExternalSurface::new(
            id,
            texture.revision.get(),
            [w, h],
            "wgpu",
            texture.image.clone(),
        );
        scene.draw_external_surface(surface, transform, 1.);
        Ok(())
    }

    // Native wgpu reports descriptor errors to an error scope. Consume them here
    // so the default uncaptured-error handler never interprets bad WGSL as fatal.
    fn checked<T>(&self, build: impl FnOnce(&wgpu::Device) -> Result<T>) -> Result<T> {
        let gpu = &self.gpu.device;
        let validation = gpu.push_error_scope(wgpu::ErrorFilter::Validation);
        let oom = gpu.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let result = build(gpu);
        let memory_error = pollster::block_on(oom.pop());
        let validation_error = pollster::block_on(validation.pop());
        if let Some(error) = memory_error.or(validation_error) {
            return Err(host(error));
        }
        result
    }

    fn readback(
        &self,
        buffer: &wgpu::Buffer,
        offset: u64,
        out: &mut [std::mem::MaybeUninit<u8>],
    ) -> Result<()> {
        let device = &self.gpu.device;
        let len = out.len();
        let dest = bindings::readback_buffer(device, None, len as u64);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, offset, &dest, 0, len as u64);
        let submission = self
            .gpu
            .queue
            .submit([encoder.finish()])
            .ok_or_else(|| host("submit failed"))?;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        dest.slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: None,
            })
            .map_err(host)?;
        rx.recv().map_err(host)?.map_err(host)?;
        {
            let data = dest.slice(..).get_mapped_range().map_err(host)?;
            out.write_copy_of_slice(&data);
        }
        dest.unmap();
        Ok(())
    }
}

fn with_device(gpu: u64, run: impl FnOnce(&mut Device) -> Result<()>) -> Result<()> {
    with_gpu(gpu, |gpu| {
        if gpu.device.is_none() {
            if gpu.window_active {
                return Err(argument(
                    "direct GPU access needs PLICO_DIRECT_GPU and a ready window frame",
                ));
            }
            let context = gpu.renderer()?.external_gpu_context();
            gpu.set_device(Some(context));
        }
        run(gpu.device.as_mut().unwrap())
    })
}

unsafe fn create(
    gpu: u64,
    out: *mut u64,
    build: impl FnOnce(&Device) -> Result<Object>,
) -> Result<()> {
    let out = output(out)?;
    with_device(gpu, |device| {
        let resource = device.checked(|_| build(device))?;
        let key = next_id()?;
        device.objects.insert(key, resource);
        unsafe { out.write(key) };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_buffer_create_v1(
    gpu: u64,
    kind: u32,
    size: u64,
    out: *mut u64,
) -> i32 {
    boundary(|| unsafe {
        create(gpu, out, |ctx| {
            let device = &ctx.gpu.device;
            let limits = device.limits();
            let (usage, max) = match kind {
                0 => (
                    BufferUsages::UNIFORM,
                    limits.max_uniform_buffer_binding_size,
                ),
                1 => (
                    BufferUsages::STORAGE,
                    limits.max_storage_buffer_binding_size,
                ),
                _ => return Err(argument("unknown buffer kind")),
            };
            if size == 0 || !size.is_multiple_of(4) || size > max || size > limits.max_buffer_size {
                return Err(argument("invalid buffer size for this device"));
            }
            Ok(Object::Buffer(device.create_buffer(
                &wgpu::BufferDescriptor {
                    label: Some("Plico C buffer"),
                    size,
                    mapped_at_creation: false,
                    usage: usage | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
                },
            )))
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_buffer_write_v1(
    gpu: u64,
    buffer: u64,
    offset: u64,
    data: *const u8,
    len: usize,
) -> i32 {
    boundary(|| {
        with_device(gpu, |ctx| {
            let buffer = ctx.buffer_region(buffer, offset, len)?;
            ctx.gpu
                .queue
                .write_buffer(buffer, offset, unsafe { input(data, len)? });
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_buffer_read_v1(
    gpu: u64,
    buffer: u64,
    offset: u64,
    out: *mut u8,
    len: usize,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        with_device(gpu, |ctx| {
            let buffer = ctx.buffer_region(buffer, offset, len)?;
            // Caller storage need not be initialized before a read.
            let dst = unsafe { std::slice::from_raw_parts_mut(out.cast().as_ptr(), len) };
            ctx.readback(buffer, offset, dst)
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_texture_create_v1(
    gpu: u64,
    width: u32,
    height: u32,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        rgba_size(width, height)?;
        unsafe {
            create(gpu, out, |ctx| {
                let device = &ctx.gpu.device;
                if width.max(height) > device.limits().max_texture_dimension_2d {
                    return Err(argument("texture exceeds device limits"));
                }
                let size = [width, height];
                let image = texture::single_level(
                    device,
                    "Plico C target",
                    size,
                    FORMAT,
                    TextureUsages::RENDER_ATTACHMENT
                        | TextureUsages::TEXTURE_BINDING
                        | TextureUsages::STORAGE_BINDING
                        | TextureUsages::COPY_DST,
                );
                let view = image.create_view(&Default::default());
                let image = Arc::new(ExternalTexture::new(image, size));
                Ok(Object::Texture(Texture {
                    image,
                    view,
                    revision: Cell::new(0),
                }))
            })
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_texture_write_v1(
    gpu: u64,
    id: u64,
    data: *const u8,
    len: usize,
) -> i32 {
    boundary(|| {
        with_device(gpu, |ctx| {
            let texture = ctx.texture(id)?;
            let [w, h] = texture.image.size();
            if len != rgba_size(w, h)? {
                return Err(argument(
                    "expected tightly packed premultiplied RGBA8 pixels",
                ));
            }
            texture::upload(&ctx.gpu.queue, texture.image.texture(), unsafe {
                input(data, len)?
            });
            texture.revision.set(next_id()?);
            Ok(())
        })
    })
}
