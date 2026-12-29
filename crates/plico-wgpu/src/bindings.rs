//! Helpers for renderer bindings whose shader slots are consecutive.
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, BindingType, Buffer, Device, ShaderStages,
    TextureViewDimension, util::DeviceExt,
};

pub const TEXTURE_2D: BindingType = sampled(TextureViewDimension::D2, false);
pub const FILTERABLE_2D: BindingType = sampled(TextureViewDimension::D2, true);
pub const UNIFORM: BindingType = uniform_slot(None);

pub const fn uniform_slot(min_binding_size: Option<wgpu::BufferSize>) -> BindingType {
    BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size,
    }
}
pub const FILTERING_SAMPLER: BindingType =
    BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

pub const fn sampled(view_dimension: TextureViewDimension, filterable: bool) -> BindingType {
    BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension,
        multisampled: false,
    }
}

pub fn uniform_buffer(device: &Device, label: Option<&str>, size: u64) -> Buffer {
    copy_target(device, label, size, wgpu::BufferUsages::UNIFORM)
}

pub fn readback_buffer(device: &Device, label: Option<&str>, size: u64) -> Buffer {
    copy_target(device, label, size, wgpu::BufferUsages::MAP_READ)
}

fn copy_target(
    device: &Device,
    label: Option<&str>,
    size: u64,
    usage: wgpu::BufferUsages,
) -> Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label,
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub fn uniform(device: &Device, label: Option<&str>, initial: &impl bytemuck::Pod) -> Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label,
        contents: bytemuck::bytes_of(initial),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// All inputs of a fullscreen effect are visible to its fragment shader.
pub fn fragment_layout<const N: usize>(
    device: &Device,
    label: &str,
    slots: [BindingType; N],
) -> BindGroupLayout {
    layout(
        device,
        Some(label),
        slots.map(|ty| (ShaderStages::FRAGMENT, ty)),
    )
}

pub fn bilinear_sampler(device: &Device, label: &str) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

pub(crate) fn sampled_group(
    device: &Device,
    label: Option<&str>,
    layout: &BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> BindGroup {
    group(
        device,
        label,
        layout,
        [
            BindingResource::TextureView(view),
            BindingResource::Sampler(sampler),
        ],
    )
}

/// Bindings appear in WGSL order, with no gaps in their binding numbers.
pub fn layout<const N: usize>(
    device: &Device,
    label: Option<&str>,
    slots: [(ShaderStages, BindingType); N],
) -> BindGroupLayout {
    let mut binding = 0;
    let entries = slots.map(|(visibility, ty)| {
        let entry = wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        binding += 1;
        entry
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label,
        entries: &entries,
    })
}

#[inline]
pub fn group<const N: usize>(
    device: &Device,
    label: Option<&str>,
    layout: &BindGroupLayout,
    resources: [BindingResource<'_>; N],
) -> BindGroup {
    let mut binding = 0;
    let entries = resources.map(|resource| {
        let entry = wgpu::BindGroupEntry { binding, resource };
        binding += 1;
        entry
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label,
        layout,
        entries: &entries,
    })
}
