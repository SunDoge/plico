//! Linux Vulkan experiment. The device, texture, and submission thread are shared.

use std::error::Error;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;

use ash::vk;
use wgpu::hal::api::Vulkan;

type OpenDevice = (wgpu::Device, wgpu::Queue, Option<u32>);

pub fn open(adapter: &wgpu::Adapter, video: bool) -> Result<OpenDevice, Box<dyn Error>> {
    let limits = wgpu::Limits::default().or_worse_values_from(&adapter.limits());
    let desc = wgpu::DeviceDescriptor {
        label: Some("Shared wgpu + libplacebo Vulkan device"),
        required_limits: limits,
        ..Default::default()
    };

    // SAFETY: The adapter comes from a Vulkan-only instance. The imported device
    // uses wgpu's extension and feature chain plus host query reset. Video mode
    // adds synchronization2 and an H.264 decode queue on the same device.
    let (device, decode_family) = unsafe {
        let hal = adapter
            .as_hal::<Vulkan>()
            .ok_or("expected a Vulkan adapter")?;
        let instance = hal.shared_instance().raw_instance();
        let physical = hal.raw_physical_device();
        let properties = instance.get_physical_device_properties(physical);
        if properties.api_version < vk::API_VERSION_1_2 {
            return Err("Vulkan 1.2 is required".into());
        }
        if video
            && (properties.api_version < vk::API_VERSION_1_3
                || hal.shared_instance().instance_api_version() < vk::API_VERSION_1_3)
        {
            return Err("FFmpeg Vulkan Video requires Vulkan 1.3".into());
        }
        let mut sync = vk::PhysicalDeviceSynchronization2Features::default();
        let mut host_query = vk::PhysicalDeviceHostQueryResetFeatures::default();
        let mut timeline = vk::PhysicalDeviceTimelineSemaphoreFeatures::default();
        let mut queried = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut host_query)
            .push_next(&mut timeline);
        if video {
            queried = queried.push_next(&mut sync);
        }
        instance.get_physical_device_features2(physical, &mut queried);
        // Rebuild the creation chain without links left behind by the query.
        host_query.p_next = std::ptr::null_mut();
        sync.p_next = std::ptr::null_mut();
        if host_query.host_query_reset != vk::TRUE || timeline.timeline_semaphore != vk::TRUE {
            return Err("Vulkan hostQueryReset and timelineSemaphore are required".into());
        }
        let family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|family| {
                family.queue_count > 0
                    && family
                        .queue_flags
                        .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            })
            .ok_or("no unified graphics and compute queue")? as u32;
        let mut extensions = hal.required_device_extensions(desc.required_features);
        let mut queues = vec![
            vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.]),
        ];
        let decode_family = if video {
            if sync.synchronization2 != vk::TRUE {
                return Err("Vulkan synchronization2 is required for decoding".into());
            }
            let supported = instance.enumerate_device_extension_properties(physical)?;
            for name in [
                ash::khr::video_queue::NAME,
                ash::khr::video_decode_queue::NAME,
                ash::khr::video_decode_h264::NAME,
            ] {
                if !supported
                    .iter()
                    .any(|ext| ext.extension_name_as_c_str() == Ok(name))
                {
                    return Err(
                        format!("missing Vulkan extension {}", name.to_string_lossy()).into(),
                    );
                }
                if !extensions.contains(&name) {
                    extensions.push(name);
                }
            }
            let count = instance.get_physical_device_queue_family_properties2_len(physical);
            let mut video_properties = vec![vk::QueueFamilyVideoPropertiesKHR::default(); count];
            let mut families: Vec<_> = video_properties
                .iter_mut()
                .map(|properties| vk::QueueFamilyProperties2::default().push_next(properties))
                .collect();
            instance.get_physical_device_queue_family_properties2(physical, &mut families);
            let flags: Vec<_> = families
                .into_iter()
                .map(|family| family.queue_family_properties)
                .collect();
            let decode = flags
                .iter()
                .zip(&video_properties)
                .position(|(family, video)| {
                    family.queue_count > 0
                        && family
                            .queue_flags
                            .contains(vk::QueueFlags::VIDEO_DECODE_KHR)
                        && video
                            .video_codec_operations
                            .contains(vk::VideoCodecOperationFlagsKHR::DECODE_H264)
                })
                .ok_or("no H.264 Vulkan decode queue")? as u32;
            if decode != family {
                queues.push(
                    vk::DeviceQueueCreateInfo::default()
                        .queue_family_index(decode)
                        .queue_priorities(&[1.]),
                );
            }
            Some(decode)
        } else {
            None
        };
        let extension_names: Vec<_> = extensions.iter().map(|name| name.as_ptr()).collect();
        let mut features = hal.physical_device_features(&extensions, desc.required_features);
        let mut info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extension_names)
            .push_next(&mut host_query);
        if video {
            info = info.push_next(&mut sync);
        }
        let raw = instance.create_device(physical, &features.add_to_device_create(info), None)?;
        let open = hal.device_from_raw(
            raw.clone(),
            None,
            &extensions,
            desc.required_features,
            &desc.required_limits,
            &desc.memory_hints,
            family,
            0,
        );
        match open {
            Ok(device) => (device, decode_family),
            Err(error) => {
                raw.destroy_device(None);
                return Err(error.into());
            }
        }
    };
    // SAFETY: The HAL device belongs to this adapter and enables the features
    // described by the same descriptor.
    let (device, queue) = unsafe { adapter.create_device_from_hal::<Vulkan>(device, &desc)? };
    Ok((device, queue, decode_family))
}

#[repr(C)]
struct Params {
    instance: vk::Instance,
    physical: vk::PhysicalDevice,
    device: vk::Device,
    extensions: *const *const c_char,
    extension_count: c_int,
    queue_family: u32,
    instance_extensions: *const *const c_char,
    instance_extension_count: c_int,
    decode_family: c_int,
    video_path: *const c_char,
    image: vk::Image,
    width: c_int,
    height: c_int,
}

unsafe extern "C" {
    fn probe_create(
        params: *const Params,
        produced: *mut vk::Semaphore,
        consumed: *mut vk::Semaphore,
    ) -> *mut c_void;
    fn probe_render(probe: *mut c_void, frame: u64) -> c_int;
    fn probe_destroy(probe: *mut c_void);
}

pub struct Bridge {
    inner: NonNull<c_void>,
    produced: vk::Semaphore,
    consumed: vk::Semaphore,
    _extensions: Vec<*const c_char>,
    _instance_extensions: Vec<*const c_char>,
    _texture: wgpu::Texture,
    _device: wgpu::Device,
}

impl Bridge {
    pub fn new(
        device: &wgpu::Device,
        texture: &wgpu::Texture,
        video: Option<(&CStr, u32)>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut produced = vk::Semaphore::null();
        let mut consumed = vk::Semaphore::null();

        // SAFETY: Both handles are owned by the same Vulkan device. The bridge
        // retains them and its calls run on the renderer's submission thread.
        let (inner, extensions, instance_extensions) = unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or("expected Vulkan device")?;
            let raw_texture = texture
                .as_hal::<Vulkan>()
                .ok_or("expected Vulkan texture")?;
            let extension_names: Vec<_> = hal
                .enabled_device_extensions()
                .iter()
                .map(|extension| extension.as_ptr())
                .collect();
            let instance_extensions: Vec<_> = hal
                .shared_instance()
                .extensions()
                .iter()
                .map(|extension| extension.as_ptr())
                .collect();
            let (path, family) = match video {
                Some((path, family)) => (path.as_ptr(), family.try_into()?),
                None => (std::ptr::null(), -1),
            };
            let inner = probe_create(
                &Params {
                    instance: hal.shared_instance().raw_instance().handle(),
                    physical: hal.raw_physical_device(),
                    device: hal.raw_device().handle(),
                    extensions: extension_names.as_ptr(),
                    extension_count: extension_names.len().try_into()?,
                    queue_family: hal.queue_family_index(),
                    instance_extensions: instance_extensions.as_ptr(),
                    instance_extension_count: instance_extensions.len().try_into()?,
                    decode_family: family,
                    video_path: path,
                    image: raw_texture.raw_handle(),
                    width: texture.width().try_into()?,
                    height: texture.height().try_into()?,
                },
                &mut produced,
                &mut consumed,
            );
            (inner, extension_names, instance_extensions)
        };
        Ok(Self {
            inner: NonNull::new(inner).ok_or("could not initialize the native video bridge")?,
            produced,
            consumed,
            _extensions: extensions,
            _instance_extensions: instance_extensions,
            _texture: texture.clone(),
            _device: device.clone(),
        })
    }

    pub fn prepare(&mut self, queue: &wgpu::Queue, frame: u64) -> Result<bool, Box<dyn Error>> {
        // SAFETY: Native rendering and wgpu submit use the same thread and
        // queue, and the previous submit signals the consumed semaphore.
        unsafe {
            let queue = queue.as_hal::<Vulkan>().ok_or("expected Vulkan queue")?;
            match probe_render(self.inner.as_ptr(), frame) {
                1 => {}
                0 => return Ok(false),
                _ => return Err("FFmpeg decode or libplacebo rendering failed".into()),
            }
            queue.add_wait_semaphore(
                self.produced,
                Some(frame),
                vk::PipelineStageFlags::ALL_COMMANDS,
            );
            queue.add_signal_semaphore(self.consumed, Some(frame));
        }
        Ok(true)
    }

    fn remove_pending(&self, queue: &wgpu::Queue) -> bool {
        // SAFETY: This queue and the semaphores are on the same device.
        let queue = unsafe { queue.as_hal::<Vulkan>() }.expect("Vulkan queue");
        let wait = queue.remove_wait_semaphore(self.produced);
        let signal = queue.remove_signal_semaphore(self.consumed);
        wait || signal
    }

    pub fn clear_pending(&self, queue: &wgpu::Queue) {
        self.remove_pending(queue);
    }

    pub fn verify_submitted(&self, queue: &wgpu::Queue) -> Result<(), Box<dyn Error>> {
        if self.remove_pending(queue) {
            return Err("Plico returned without submitting the handoff semaphores".into());
        }
        Ok(())
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        // SAFETY: The C bridge drains GPU work before destroying the wrappers
        // and semaphores. Rust drops the device and texture clones afterwards.
        unsafe { probe_destroy(self.inner.as_ptr()) }
    }
}
