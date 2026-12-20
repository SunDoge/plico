//! Offscreen capture for tests, documentation, and offline exports.
mod golden;
mod retained;
mod viewport;
pub use golden::{GoldenError, GoldenTolerance, PixelDiff};
use image::ImageEncoder as _;
use plico_renderer::{FrameSource, Scene, TextContext, image::unpremultiply_rgba8};
pub use retained::CaptureReuseStats;
use retained::RetainedCapture;
use snafu::Snafu;
use std::{
    fs::File,
    io::{BufWriter, Write as _},
    path::Path,
    sync::Arc,
    time::Instant,
};
pub use viewport::CaptureViewport;

/// Exact CPU and renderer stages for the final pass of an offscreen capture.
///
/// Unlike the window HUD this is a raw sample, not an exponential average.
/// PNG encoding is deliberately excluded.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct CaptureProfile {
    /// Retained nodes participating in the captured frame.
    pub node_count: usize,
    /// Application declaration, retained update and layout time.
    pub build_frame_ms: f64,
    /// Application declaration time; zero when retained declarations were reused.
    pub declaration_ms: f64,
    /// Retained-node synchronization time.
    pub sync_ms: f64,
    /// Layout, flatten and retained presentation-update time.
    pub backend_ms: f64,
    /// Declaration settle passes in the captured frame.
    pub declaration_passes: u64,
    /// Taffy layout runs in the captured frame.
    pub layout_runs: u64,
    /// Retained nodes visited by flattening in the captured frame.
    pub flatten_visits: u64,
    /// Backend-neutral paint scene assembly time.
    pub scene_ms: f64,
    /// Commands in the backend-neutral captured scene.
    pub scene_commands: u64,
    /// Whether the complete backend-neutral Scene was reused.
    pub scene_reused: bool,
    /// Renderer draw and offscreen readback wall time.
    pub draw_ms: f64,
    /// Backend renderer stages when the selected backend exposes them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renderer: Option<plico_renderer::FrameBudgetSample>,
}

/// A rendered, premultiplied-RGBA frame in physical pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedFrame {
    width: u32,
    height: u32,
    rgba: Arc<Vec<u8>>,
}
impl AsRef<[u8]> for CapturedFrame {
    fn as_ref(&self) -> &[u8] {
        self.rgba()
    }
}
impl CapturedFrame {
    /// PNG files use straight alpha; captured pixels remain premultiplied.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), CaptureError> {
        self.write_png_path(path.as_ref()).map_err(Into::into)
    }

    fn write_png_path(&self, path: &Path) -> image::ImageResult<()> {
        let mut pixels = self.rgba().to_vec();
        unpremultiply_rgba8(&mut pixels);
        let mut writer = BufWriter::new(File::create(path)?);
        image::codecs::png::PngEncoder::new(&mut writer).write_image(
            &pixels,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
        )?;
        writer.flush()?;
        Ok(())
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    pub(crate) fn rgba_mut(&mut self) -> &mut [u8] {
        Arc::make_mut(&mut self.rgba).as_mut_slice()
    }
    pub fn into_rgba(self) -> Vec<u8> {
        Arc::unwrap_or_clone(self.rgba)
    }

    /// Convert captured pixels to straight alpha in place, reusing the readback allocation.
    pub fn into_straight_rgba(self) -> Vec<u8> {
        let mut pixels = self.into_rgba();
        unpremultiply_rgba8(&mut pixels);
        pixels
    }

    /// Construct a frame from renderer-native premultiplied RGBA8 pixels.
    pub fn from_premultiplied_rgba(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<Self, CaptureError> {
        let expected = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(rgba.len()) {
            return Err(CaptureError::InvalidOptions);
        }
        Ok(Self {
            width,
            height,
            rgba: rgba.into(),
        })
    }
}

#[derive(Debug, Snafu)]
pub enum CaptureError {
    #[snafu(display("capture dimensions must be nonzero and scale must be finite and positive"))]
    InvalidOptions,
    #[snafu(context(false), display("PNG encoding failed: {source}"))]
    Image { source: image::ImageError },
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    #[snafu(display("wgpu capture is unavailable on this platform"))]
    UnsupportedPlatform,
    #[snafu(context(false), display("capture frame failed: {source}"))]
    Frame {
        source: plico_renderer::FrameSourceError,
    },
    #[snafu(context(false), display("wgpu capture failed: {source}"))]
    Wgpu { source: plico_wgpu::Error },
}

fn configure_text(
    renderer: &mut plico_wgpu::Renderer,
    text: &mut TextContext,
    scale: f64,
) -> Result<(), CaptureError> {
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    {
        renderer.configure_text(text, scale).map_err(Into::into)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (renderer, text, scale);
        Err(CaptureError::UnsupportedPlatform)
    }
}

pub(crate) fn dimensions(width: u32, height: u32, scale: f64) -> Result<(u32, u32), CaptureError> {
    if width == 0 || height == 0 || !scale.is_finite() || scale <= 0. {
        return Err(CaptureError::InvalidOptions);
    }
    let width = f64::from(width) * scale;
    let height = f64::from(height) * scale;
    if !width.is_finite()
        || !height.is_finite()
        || width > u32::MAX as f64
        || height > u32::MAX as f64
    {
        return Err(CaptureError::InvalidOptions);
    }
    let (width, height) = (width.round() as u32, height.round() as u32);
    if width == 0 || height == 0 {
        return Err(CaptureError::InvalidOptions);
    }
    Ok((width, height))
}

/// Logical capture extent, render scale and bounded async polling budget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaptureOptions {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    /// Extra passes after the initial frame. Zero captures the first frame.
    pub settle_passes: usize,
}

impl CaptureOptions {
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            scale: 1.,
            settle_passes: 8,
        }
    }
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self::new(800, 600)
    }
}

/// Render one offscreen frame. For a sequence, reuse a [`CaptureSession`].
pub fn capture(
    source: &mut dyn FrameSource,
    options: CaptureOptions,
) -> Result<CapturedFrame, CaptureError> {
    CaptureSession::default().render(source, options)
}

/// Reuse GPU pipelines and offscreen resources across frames. Low-level
/// captures also retain text caches. Scripted previews create their own
/// source, clock and text context for each scenario.
#[derive(Default)]
pub struct CaptureSession {
    renderer: Option<Box<plico_wgpu::Renderer>>,
    text: Option<(f64, TextContext)>,
    retained: Option<RetainedCapture>,
    reuse_stats: CaptureReuseStats,
    force_general_pipelines: bool,
    force_no_occlusion_culling: bool,
    force_no_ring_splitting: bool,
}
impl CaptureSession {
    /// Compare captures with every quad class drawn by the general shader.
    pub fn force_general_pipelines(&mut self, force: bool) {
        self.retained = None;
        self.force_general_pipelines = force;
        if let Some(renderer) = &mut self.renderer {
            renderer.force_general_pipelines(force);
        }
    }
    /// Disable conservative painter-order culling for pixel/performance A/Bs.
    pub fn force_no_occlusion_culling(&mut self, force: bool) {
        self.retained = None;
        self.force_no_occlusion_culling = force;
        if let Some(renderer) = &mut self.renderer {
            renderer.force_no_occlusion_culling(force);
        }
    }
    /// Disable large border-only scissor splitting for pixel/performance A/Bs.
    pub fn force_no_ring_splitting(&mut self, force: bool) {
        self.retained = None;
        self.force_no_ring_splitting = force;
        if let Some(renderer) = &mut self.renderer {
            renderer.force_no_ring_splitting(force);
        }
    }
    /// Renderer CPU stages and GPU time from the most recent capture.
    pub fn last_frame_budget(&self) -> Option<plico_renderer::FrameBudgetSample> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.frame_budget())
    }
    /// Renderer batching and specialized-pipeline counters from the latest capture.
    pub fn last_batch_stats(&self) -> Option<plico_wgpu::FrameBatchStats> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.batch_stats())
    }
    /// Name reported by the active GPU adapter, for reproducible profiling.
    pub fn adapter_name(&self) -> Option<&str> {
        self.renderer
            .as_ref()
            .map(|renderer| renderer.adapter_info().name.as_str())
    }
    fn renderer(&mut self) -> Result<&mut plico_wgpu::Renderer, CaptureError> {
        if self.renderer.is_none() {
            let mut renderer = Box::new(pollster::block_on(plico_wgpu::Renderer::new())?);
            renderer.force_general_pipelines(self.force_general_pipelines);
            renderer.force_no_occlusion_culling(self.force_no_occlusion_culling);
            renderer.force_no_ring_splitting(self.force_no_ring_splitting);
            self.renderer = Some(renderer);
        }
        Ok(self.renderer.as_deref_mut().unwrap())
    }

    pub(crate) fn configured_renderer(
        &mut self,
        text: &mut TextContext,
        scale: f64,
    ) -> Result<&mut plico_wgpu::Renderer, CaptureError> {
        let renderer = self.renderer()?;
        configure_text(renderer, text, scale)?;
        Ok(renderer)
    }

    pub fn render(
        &mut self,
        source: &mut dyn FrameSource,
        options: CaptureOptions,
    ) -> Result<CapturedFrame, CaptureError> {
        self.render_profiled(source, options)
            .map(|(frame, _)| frame)
    }

    /// Render with a caller-owned text context to preserve the source's text metrics.
    pub fn render_with_text(
        &mut self,
        source: &mut dyn FrameSource,
        text: &mut TextContext,
        options: CaptureOptions,
    ) -> Result<CapturedFrame, CaptureError> {
        render_with_text(source, self.renderer()?, text, options).map(|(frame, _)| frame)
    }

    pub fn render_profiled(
        &mut self,
        source: &mut dyn FrameSource,
        options: CaptureOptions,
    ) -> Result<(CapturedFrame, CaptureProfile), CaptureError> {
        let (renderer, text) = self.context(options.try_into()?)?;
        render_with_text(source, renderer, text, options)
    }

    /// Build and settle a source at the capture's logical size and scale.
    /// Retains the same text provider and metrics as the next captured frame
    /// without submitting a GPU frame or reading back any pixels.
    pub fn prepare(
        &mut self,
        source: &mut dyn FrameSource,
        options: CaptureOptions,
    ) -> Result<(), CaptureError> {
        self.prepare_viewport(source, options.try_into()?)
    }
    /// Prepare an exact physical capture target without submitting a GPU frame.
    pub fn prepare_viewport(
        &mut self,
        source: &mut dyn FrameSource,
        viewport: CaptureViewport,
    ) -> Result<(), CaptureError> {
        let (_, text) = self.context(viewport)?;
        prepare_with_text(source, text, viewport)
    }

    fn context(
        &mut self,
        options: CaptureViewport,
    ) -> Result<(&mut plico_wgpu::Renderer, &mut TextContext), CaptureError> {
        self.renderer()?;
        let renderer = self.renderer.as_deref_mut().unwrap();
        let (scale, text) = self.text.get_or_insert_with(|| (0., TextContext::new()));
        if *scale != options.scale {
            configure_text(renderer, text, options.scale)?;
            *scale = options.scale;
        }
        Ok((renderer, text))
    }
}

pub(crate) fn prepare_with_text(
    source: &mut dyn FrameSource,
    text: &mut TextContext,
    viewport: CaptureViewport,
) -> Result<(), CaptureError> {
    build_scene(source, text, viewport).map(|_| ())
}

pub(crate) fn render_with_text(
    source: &mut dyn FrameSource,
    renderer: &mut plico_wgpu::Renderer,
    text: &mut TextContext,
    options: CaptureOptions,
) -> Result<(CapturedFrame, CaptureProfile), CaptureError> {
    let options: CaptureViewport = options.try_into()?;
    let (width, height) = options.physical;
    let PreparedScene {
        scene,
        node_count,
        build_frame_ms,
        scene_ms,
    } = build_scene(source, text, options)?;
    let draw_started = Instant::now();
    let rgba = renderer.render_scene(
        &scene,
        [width, height],
        source.base_color().components,
        false,
    )?;
    let mut source_stats = plico_renderer::FrameStats::default();
    source.augment_frame_stats(&mut source_stats);
    let profile = CaptureProfile {
        node_count,
        build_frame_ms,
        declaration_ms: source_stats.sample_declaration_ms,
        sync_ms: source_stats.sample_sync_ms,
        backend_ms: source_stats.sample_backend_ms,
        declaration_passes: source_stats.declaration_passes,
        layout_runs: source_stats.layout_runs,
        flatten_visits: source_stats.flatten_visits,
        scene_ms,
        scene_commands: scene.commands.len() as u64,
        scene_reused: source_stats.scene_reused,
        draw_ms: draw_started.elapsed().as_secs_f64() * 1_000.,
        renderer: Some(renderer.frame_budget()),
    };
    Ok((
        CapturedFrame {
            width,
            height,
            rgba: rgba.into(),
        },
        profile,
    ))
}

struct PreparedScene {
    scene: Scene,
    node_count: usize,
    build_frame_ms: f64,
    scene_ms: f64,
}

fn build_scene(
    source: &mut dyn FrameSource,
    text: &mut TextContext,
    options: CaptureViewport,
) -> Result<PreparedScene, CaptureError> {
    for pass in 0..=options.settle_passes {
        let mut scene = Scene::new();
        let (node_count, build_frame_ms, scene_ms) =
            source.render_logical_frame(&mut scene, text, options.logical, options.scale)?;
        if pass == options.settle_passes || !source.poll_async() {
            return Ok(PreparedScene {
                scene,
                node_count,
                build_frame_ms,
                scene_ms,
            });
        }
    }
    unreachable!("bounded settle loop always builds its final pass")
}
