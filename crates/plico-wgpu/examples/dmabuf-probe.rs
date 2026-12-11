//! Linux Vulkan DMA-BUF import through Plico's ordinary external-surface path.

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use plico_renderer::{ExternalSurface, Scene};
    use plico_wgpu::{ExternalTexture, Renderer};
    use std::sync::Arc;
    use wgpu_dmabuf::{
        format::{Fourcc, LINEAR},
        testkit::GbmAllocator,
    };

    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    const WIDTH: u32 = 256;
    const HEIGHT: u32 = 256;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
    });
    let adapter = if std::env::var_os("WGPU_ADAPTER_NAME").is_some() {
        pollster::block_on(wgpu::util::initialize_adapter_from_env(&instance, None))?
    } else {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))?
    };
    let adapter_name = adapter.get_info().name;
    if let Some(modifier) = std::env::args().nth(1) {
        let modifier = u64::from_str_radix(modifier.trim_start_matches("0x"), 16)?;
        return check_nv12_modifier(&adapter, modifier);
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;

    let allocator = GbmAllocator::open_default().ok_or("no usable DRM render node")?;
    let buffer = allocator.allocate_linear(WIDTH, HEIGHT, Fourcc::Argb8888, |x, y| {
        let red = (x.wrapping_mul(3).wrapping_add(11) % 256) as u8;
        let green = (y.wrapping_mul(5).wrapping_add(29) % 256) as u8;
        let blue = ((x ^ y) % 256) as u8;
        [blue, green, red, 255]
    })?;
    if buffer.dmabuf.modifier != LINEAR {
        return Err(format!(
            "GBM returned modifier {:#x}, expected LINEAR",
            buffer.dmabuf.modifier
        )
        .into());
    }
    let [plane] = buffer.dmabuf.planes.as_slice() else {
        return Err("expected one ARGB8888 plane".into());
    };
    let desc = wgpu::TextureDescriptor {
        label: Some("Plico DMA-BUF probe"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    };
    let uses = wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC;
    let hal_desc = wgpu::hal::TextureDescriptor {
        label: desc.label,
        size: desc.size,
        mip_level_count: desc.mip_level_count,
        sample_count: desc.sample_count,
        dimension: desc.dimension,
        format: desc.format,
        usage: uses,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        texture_binding_view_dimension: None,
        view_formats: Vec::new(),
    };
    type Vulkan = wgpu::hal::api::Vulkan;
    let hal_texture = {
        // SAFETY: the descriptor matches the GBM allocation above. Vulkan
        // owns the duplicated fd; the GBM object keeps its original handle.
        let hal_device = unsafe { device.as_hal::<Vulkan>() }.ok_or("expected Vulkan device")?;
        unsafe {
            hal_device.texture_from_dmabuf_fd(
                plane.fd.try_clone()?,
                &hal_desc,
                buffer.dmabuf.modifier,
                u64::from(plane.stride),
                u64::from(plane.offset),
            )
        }
        .map_err(|error| format!("DMA-BUF import on {adapter_name}: {error}"))?
    };
    // SAFETY: the same Vulkan device imported the matching descriptor. The
    // CPU-filled shared image is initialized in GENERAL layout (the combined
    // read uses), so core must preserve its contents on first access.
    let texture =
        unsafe { device.create_texture_from_hal::<Vulkan>(hal_texture, &desc, uses, true) };

    let mut renderer = pollster::block_on(Renderer::from_device(adapter, device, queue))?;
    let resource = Arc::new(ExternalTexture::new(texture, [WIDTH, HEIGHT]));
    let mut scene = Scene::new();
    scene.draw_external_surface(
        ExternalSurface::new(1, 1, [WIDTH, HEIGHT], "wgpu", resource),
        kurbo::Affine::IDENTITY,
        1.,
    );
    let pixels = renderer.render_scene(&scene, [WIDTH, HEIGHT], [0., 0., 0., 1.], false)?;

    for [x, y] in [[0, 0], [17, 31], [128, 64], [255, 255]] {
        let offset = ((y * WIDTH + x) * 4) as usize;
        let actual = &pixels[offset..offset + 4];
        let expected = [
            (x.wrapping_mul(3).wrapping_add(11) % 256) as u8,
            (y.wrapping_mul(5).wrapping_add(29) % 256) as u8,
            ((x ^ y) % 256) as u8,
            255,
        ];
        if actual != expected {
            return Err(format!(
                "DMA-BUF sample mismatch at ({x},{y}): {actual:?} != {expected:?}"
            )
            .into());
        }
    }

    println!(
        "PASS: GBM {WIDTH}x{HEIGHT} ARGB8888 DMA-BUF imported into wgpu and composed by Plico on {adapter_name}"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
fn check_nv12_modifier(
    adapter: &wgpu::Adapter,
    modifier: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    use wgpu_dmabuf::ash::vk;

    // SAFETY: the adapter is kept alive while the borrowed Vulkan handles are used.
    let hal =
        unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }.ok_or("expected a Vulkan adapter")?;
    let instance = hal.shared_instance().raw_instance();
    let physical = hal.raw_physical_device();
    let format = vk::Format::G8_B8R8_2PLANE_420_UNORM;
    let mut list = vk::DrmFormatModifierPropertiesListEXT::default();
    // SAFETY: Vulkan writes the required list length to the extension structure.
    unsafe {
        instance.get_physical_device_format_properties2(
            physical,
            format,
            &mut vk::FormatProperties2::default().push_next(&mut list),
        );
    }
    let mut properties = vec![
        vk::DrmFormatModifierPropertiesEXT::default();
        list.drm_format_modifier_count as usize
    ];
    let mut list = vk::DrmFormatModifierPropertiesListEXT::default()
        .drm_format_modifier_properties(&mut properties);
    // SAFETY: the supplied array has the length returned by the first query.
    unsafe {
        instance.get_physical_device_format_properties2(
            physical,
            format,
            &mut vk::FormatProperties2::default().push_next(&mut list),
        );
    }
    let property = properties
        .iter()
        .find(|entry| entry.drm_format_modifier == modifier)
        .ok_or_else(|| {
            let supported: Vec<_> = properties
                .iter()
                .map(|entry| format!("{:#018x}", entry.drm_format_modifier))
                .collect();
            format!(
                "{} does not advertise Vulkan NV12 modifier {modifier:#018x} (available: {})",
                adapter.get_info().name,
                supported.join(", ")
            )
        })?;

    let mut modifier_info = vk::PhysicalDeviceImageDrmFormatModifierInfoEXT::default()
        .drm_format_modifier(modifier)
        .sharing_mode(vk::SharingMode::EXCLUSIVE);
    let mut external_info = vk::PhysicalDeviceExternalImageFormatInfo::default()
        .handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
    let image = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(format)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
        .usage(vk::ImageUsageFlags::SAMPLED)
        .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
        .push_next(&mut modifier_info)
        .push_next(&mut external_info);
    let mut external_properties = vk::ExternalImageFormatProperties::default();
    // SAFETY: all structures chained into the query live for the call.
    unsafe {
        instance
            .get_physical_device_image_format_properties2(
                physical,
                &image,
                &mut vk::ImageFormatProperties2::default().push_next(&mut external_properties),
            )
            .map_err(|error| {
                format!(
                    "Vulkan sampled NV12 DMA-BUF query for {} modifier {modifier:#018x}: {error}",
                    adapter.get_info().name,
                )
            })?;
    }
    let features = external_properties
        .external_memory_properties
        .external_memory_features;
    println!(
        "adapter={} nv12_modifier={modifier:#018x} memory_planes={} importable={} features={features:?}",
        adapter.get_info().name,
        property.drm_format_modifier_plane_count,
        features.contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE),
    );
    if !features.contains(vk::ExternalMemoryFeatureFlags::IMPORTABLE) {
        return Err("Vulkan cannot import this modifier as a sampled NV12 DMA-BUF".into());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Err("dmabuf-probe is Linux-only".into())
}
