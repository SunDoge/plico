use super::{
    GstreamerNv12Frame, GstreamerSnapshot, GstreamerState,
    native_frames::{Colorimetry, Planes},
};
use plico_renderer::{
    ExternalSurface, GpuContext, PaintContext, WakeCallback, Widget, WidgetChanges,
    WidgetRasterImage,
};
use plico_wgpu::{ExternalGpuContext, ExternalNv12Texture};
use std::{
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

static NEXT_SURFACE_ID: AtomicU64 = AtomicU64::new(1);

/// Native video painted into a Plico layout slot on the window's wgpu device.
pub struct GstreamerSurface {
    snapshot: Arc<Mutex<GstreamerSnapshot>>,
    wake: Arc<Mutex<Option<WakeCallback>>>,
    gpu: Option<ExternalGpuContext>,
    textures: Option<Nv12Textures>,
    last_planes: Weak<Planes>,
    raster: Option<(u64, WidgetRasterImage)>,
    id: u64,
    revision: u64,
    status: Status,
    progress_interval: Duration,
}

#[derive(Default)]
struct Status {
    state: GstreamerState,
    wants_playback: bool,
    position: Duration,
    duration: Option<Duration>,
    seekable: bool,
    error: Option<String>,
}

impl Status {
    fn update(&mut self, snapshot: &GstreamerSnapshot, progress_interval: Duration) -> bool {
        let position_changed = snapshot.position != self.position
            && (snapshot.state != GstreamerState::Playing
                || snapshot.position < self.position
                || snapshot.position.saturating_sub(self.position) >= progress_interval);
        if !position_changed
            && self.state == snapshot.state
            && self.wants_playback == snapshot.wants_playback
            && self.duration == snapshot.duration
            && self.seekable == snapshot.seekable
            && self.error == snapshot.error
        {
            return false;
        }
        self.state = snapshot.state;
        self.wants_playback = snapshot.wants_playback;
        self.position = snapshot.position;
        self.duration = snapshot.duration;
        self.seekable = snapshot.seekable;
        self.error.clone_from(&snapshot.error);
        true
    }
}

impl GstreamerSurface {
    pub(super) fn new(
        snapshot: Arc<Mutex<GstreamerSnapshot>>,
        wake: Arc<Mutex<Option<WakeCallback>>>,
    ) -> Self {
        Self {
            snapshot,
            wake,
            gpu: None,
            textures: None,
            last_planes: Weak::new(),
            raster: None,
            id: NEXT_SURFACE_ID.fetch_add(1, Ordering::Relaxed),
            revision: 0,
            status: Status::default(),
            progress_interval: Duration::ZERO,
        }
    }

    /// Set the minimum media-time advance that refreshes the host view during
    /// ordinary playback. State, timeline and error changes still refresh
    /// immediately, and video frames are painted independently. The default
    /// of zero refreshes the host view on every position change.
    pub fn with_progress_interval(mut self, interval: Duration) -> Self {
        self.progress_interval = interval;
        self
    }

    fn upload(&mut self, frame: &GstreamerNv12Frame) -> bool {
        let Some(gpu) = &self.gpu else { return false };
        let weak = Arc::downgrade(&frame.pixels);
        if self.last_planes.ptr_eq(&weak) {
            return false;
        }
        let size = frame.dimensions();
        if size
            .into_iter()
            .any(|side| side > gpu.device.limits().max_texture_dimension_2d)
        {
            return false;
        }
        if self
            .textures
            .as_ref()
            .is_none_or(|texture| texture.surface.size() != size || texture.color != frame.color)
        {
            self.textures = Some(Nv12Textures::new(&gpu.device, size, frame.color));
        }
        self.textures
            .as_ref()
            .expect("video textures")
            .upload(&gpu.queue, frame);
        self.raster = None;
        self.last_planes = weak;
        self.revision = self.revision.wrapping_add(1);
        true
    }
}

impl Widget for GstreamerSurface {
    fn accepts_input(&self) -> bool {
        false
    }

    fn set_gpu_context(&mut self, context: Option<GpuContext>) {
        self.gpu =
            context.and_then(|context| context.downcast_ref::<ExternalGpuContext>().cloned());
        self.textures = None;
        self.last_planes = Weak::new();
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        *self.wake.lock().unwrap() = Some(wake);
    }

    fn poll_async_changes(&mut self) -> WidgetChanges {
        let snapshot = self.snapshot.lock().unwrap().clone();
        let mut changes = WidgetChanges::empty();
        if self.status.update(&snapshot, self.progress_interval) {
            changes |= WidgetChanges::HOST_VIEW;
        }
        let changed = if let Some(frame) = snapshot.nv12_frame {
            self.upload(&frame)
        } else if let Some(frame) = snapshot.frame {
            let id = frame.image.pixel_blob().id();
            if self
                .raster
                .as_ref()
                .is_some_and(|(current, _)| *current == id)
            {
                false
            } else {
                self.raster = Some((id, WidgetRasterImage::from_bitmap(&frame.image)));
                self.last_planes = Weak::new();
                true
            }
        } else {
            false
        };
        if changed {
            changes |= WidgetChanges::REDRAW;
        }
        changes
    }

    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        let raster = self.raster.as_ref().map(|(_, image)| image);
        let size = if let Some(raster) = raster {
            raster.dimensions()
        } else if let Some(textures) = &self.textures {
            textures.surface.size()
        } else {
            return;
        };
        let [available_width, available_height] = cx.size().map(f64::from);
        let [width, height] = size.map(f64::from);
        let scale = (available_width / width).min(available_height / height);
        if scale <= 0. {
            return;
        }
        let [width, height] = [width * scale, height * scale];
        let rect = [
            (available_width - width) * 0.5,
            (available_height - height) * 0.5,
            width,
            height,
        ];
        if let Some(raster) = raster {
            cx.draw_raster_image_in(raster, rect);
        } else if let Some(textures) = &self.textures {
            let surface = ExternalSurface::new(
                self.id,
                self.revision,
                size,
                "wgpu",
                textures.surface.clone(),
            );
            cx.draw_external_surface_in(surface, rect);
        }
    }
}

struct Nv12Textures {
    surface: Arc<ExternalNv12Texture>,
    planes: [wgpu::Texture; 2],
    color: Colorimetry,
}

impl Nv12Textures {
    fn new(device: &wgpu::Device, size: [u32; 2], color: Colorimetry) -> Self {
        let planes = [
            (wgpu::TextureFormat::R8Unorm, size),
            (
                wgpu::TextureFormat::Rg8Unorm,
                size.map(|side| side.div_ceil(2)),
            ),
        ]
        .map(|(format, [width, height])| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Plico GStreamer video plane"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                texture_binding_view_dimension: None,
                format,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let surface = ExternalNv12Texture::new(
            planes[0].clone(),
            planes[1].clone(),
            color.matrix,
            color.full_range,
            color.siting,
        )
        .expect("matching NV12 plane textures");
        Self {
            surface: Arc::new(surface),
            planes,
            color,
        }
    }

    fn upload(&self, queue: &wgpu::Queue, frame: &GstreamerNv12Frame) {
        let (luma, chroma) = frame.planes();
        for ((texture, pixels), channels) in self.planes.iter().zip([luma, chroma]).zip([1, 2]) {
            queue.write_texture(
                texture.as_image_copy(),
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(texture.width() * channels),
                    rows_per_image: Some(texture.height()),
                },
                texture.size(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
