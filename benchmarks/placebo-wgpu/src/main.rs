mod vulkan;

use std::error::Error;
use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kurbo::Affine;
use plico_renderer::{ExternalSurface, Scene};
use plico_wgpu::{ExternalTexture, Renderer};

use vulkan::Bridge;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BACKGROUND: [f32; 4] = [0., 0., 0., 1.];
const VERIFIED_FRAMES: u64 = 16;
const TIMED_FRAMES: u64 = 240;
const VIDEO_FRAME_LIMIT: u64 = 300;
const PIXEL_STRIDE: u64 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64;

fn texture(
    device: &wgpu::Device,
    label: &str,
    [width, height]: [u32; 2],
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format: FORMAT,
        usage,
        view_formats: &[],
    })
}

fn scene(shared: &Arc<ExternalTexture>, revision: u64) -> Scene {
    let mut scene = Scene::new();
    scene.draw_external_surface(
        ExternalSurface::new(1, revision, shared.size(), "wgpu", Arc::clone(shared) as _),
        Affine::IDENTITY,
        1.,
    );
    scene
}

fn copy_center(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    readback: &wgpu::Buffer,
    offset: u64,
) {
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: texture.width() / 2,
                y: texture.height() / 2,
                z: 0,
            },
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset,
                ..Default::default()
            },
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
}

fn frame(
    renderer: &mut Renderer,
    queue: &wgpu::Queue,
    bridge: &mut Bridge,
    shared: &Arc<ExternalTexture>,
    destination: &wgpu::TextureView,
    number: u64,
) -> Result<bool, Box<dyn Error>> {
    if !bridge.prepare(queue, number)? {
        return Ok(false);
    }
    let rendered = renderer.render_scene_to_view(
        &scene(shared, number),
        shared.size(),
        BACKGROUND,
        false,
        destination,
        FORMAT,
    );
    if !matches!(rendered, Ok(true)) {
        bridge.clear_pending(queue);
        return Err(match rendered {
            Err(error) => error.into(),
            Ok(_) => "Plico skipped a changed frame".into(),
        });
    }
    bridge.verify_submitted(queue)?;
    Ok(true)
}

fn run(
    renderer: &mut Renderer,
    size: [u32; 2],
    video: Option<(&CStr, u32)>,
) -> Result<(), Box<dyn Error>> {
    let gpu = renderer.external_gpu_context();
    let device = &gpu.device;
    let queue = &gpu.queue;
    let shared = Arc::new(ExternalTexture::new(
        texture(
            device,
            "libplacebo output and Plico sampling source",
            size,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ),
        size,
    ));
    let output = texture(
        device,
        "Plico offscreen destination",
        size,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = output.create_view(&Default::default());

    // Set wgpu's texture tracker to initialized + RESOURCE before native writes.
    // The initial layout transition and clear happen only on this first render.
    renderer.render_scene_to_view(&scene(&shared, 0), size, BACKGROUND, false, &view, FORMAT)?;
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let mut bridge = Bridge::new(device, shared.texture(), video)?;
    let initial_uploads = renderer.image_cache_stats().2;

    if video.is_some() {
        return run_video(renderer, &mut bridge, &shared, &output);
    }

    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("verification of Plico output only"),
        size: PIXEL_STRIDE * (VERIFIED_FRAMES + 1),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for number in 1..=VERIFIED_FRAMES {
        assert!(frame(renderer, queue, &mut bridge, &shared, &view, number)?);
        copy_center(
            device,
            queue,
            &output,
            &readback,
            (number - 1) * PIXEL_STRIDE,
        );
    }
    device.poll(wgpu::PollType::wait_indefinitely())?;

    let start = Instant::now();
    for number in VERIFIED_FRAMES + 1..=VERIFIED_FRAMES + TIMED_FRAMES {
        assert!(frame(renderer, queue, &mut bridge, &shared, &view, number)?);
    }
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let elapsed = start.elapsed();

    copy_center(
        device,
        queue,
        &output,
        &readback,
        VERIFIED_FRAMES * PIXEL_STRIDE,
    );
    let data = map_output(device, &readback)?;
    for slot in 0..=VERIFIED_FRAMES {
        let start = (slot * PIXEL_STRIDE) as usize;
        let pixel = &data[start..start + 4];
        let number = if slot == VERIFIED_FRAMES {
            VERIFIED_FRAMES + TIMED_FRAMES
        } else {
            slot + 1
        };
        let channel = ((number - 1) % 2) as usize;
        assert!(
            pixel[channel] >= 253 && pixel[1 - channel] <= 2 && pixel[2] <= 2 && pixel[3] == 255,
            "frame {number} has wrong color {pixel:?}",
        );
    }

    let uploads = renderer.image_cache_stats().2 - initial_uploads;
    assert_eq!(uploads, 0, "Plico uploaded an image");
    println!(
        "{}x{}: {} output samples verified, {} timed frames, {:.2} ms/frame ({:.1} frames/s), {} Plico image uploads",
        size[0],
        size[1],
        VERIFIED_FRAMES + 1,
        TIMED_FRAMES,
        elapsed.as_secs_f64() * 1000. / TIMED_FRAMES as f64,
        TIMED_FRAMES as f64 / elapsed.as_secs_f64(),
        uploads,
    );
    Ok(())
}

fn map_output<'a>(
    device: &wgpu::Device,
    readback: &'a wgpu::Buffer,
) -> Result<wgpu::BufferView, Box<dyn Error>> {
    let (send, receive) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receive.recv_timeout(Duration::from_secs(5))??;
    Ok(readback.slice(..).get_mapped_range()?)
}

fn run_video(
    renderer: &mut Renderer,
    bridge: &mut Bridge,
    shared: &Arc<ExternalTexture>,
    output: &wgpu::Texture,
) -> Result<(), Box<dyn Error>> {
    let gpu = renderer.external_gpu_context();
    let view = output.create_view(&Default::default());
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("decoded frame pixel checks"),
        size: PIXEL_STRIDE * VIDEO_FRAME_LIMIT,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let initial_uploads = renderer.image_cache_stats().2;
    let start = Instant::now();
    let mut frames = 0;
    for number in 1..=VIDEO_FRAME_LIMIT {
        if !frame(renderer, &gpu.queue, bridge, shared, &view, number)? {
            break;
        }
        copy_center(
            &gpu.device,
            &gpu.queue,
            output,
            &readback,
            (number - 1) * PIXEL_STRIDE,
        );
        frames = number;
    }
    if frames == 0 {
        return Err("no video frames decoded".into());
    }

    let data = map_output(&gpu.device, &readback)?;
    let alternating = std::env::var_os("PLICO_PROBE_VERIFY_ALTERNATING").is_some();
    for slot in 0..frames {
        let start = (slot * PIXEL_STRIDE) as usize;
        let pixel = &data[start..start + 4];
        let channel = (slot % 2) as usize;
        assert!(
            pixel[3] == 255
                && (!alternating
                    || (pixel[channel] >= 200 && pixel[1 - channel] <= 50 && pixel[2] <= 50)),
            "decoded frame {} has unexpected color {pixel:?}",
            slot + 1,
        );
    }
    let uploads = renderer.image_cache_stats().2 - initial_uploads;
    assert_eq!(uploads, 0, "Plico uploaded a decoded image");
    let [width, height] = shared.size();
    println!(
        "{width}x{height}: {frames} Vulkan-decoded frames with checked output samples, {:.2} ms/frame including readback, {uploads} Plico image uploads",
        start.elapsed().as_secs_f64() * 1000. / frames as f64,
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut instance = wgpu::InstanceDescriptor::new_without_display_handle();
    instance.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(instance);
    let preference = if std::env::var("PLICO_POWER_PREFERENCE").as_deref() == Ok("high") {
        wgpu::PowerPreference::HighPerformance
    } else {
        wgpu::PowerPreference::LowPower
    };
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: preference,
        ..Default::default()
    }))?;
    let info = adapter.get_info();
    println!("{} ({:?}, {})", info.name, info.backend, info.driver_info);
    let path = std::env::var_os("PLICO_PROBE_VIDEO")
        .map(|path| CString::new(path.as_os_str().as_bytes()))
        .transpose()?;
    let (device, queue, decode_family) = vulkan::open(&adapter, path.is_some())?;
    let video = path.as_deref().zip(decode_family);
    let mut renderer = pollster::block_on(Renderer::from_device(adapter, device, queue))?;
    run(&mut renderer, [1920, 1080], video)?;
    run(&mut renderer, [3840, 2160], video)?;
    Ok(())
}
