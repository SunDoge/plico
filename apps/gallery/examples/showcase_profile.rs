//! Measure the live Showcase's automatic animations in a native window or on a virtual clock.
use gallery::{Page, retained_gallery::RetainedGallery};
use plico_desktop::testing::{Command, dispatch};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::TreeSource;
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

#[path = "showcase_profile/queued.rs"]
mod queued;

#[derive(usage_rs::Cli)]
struct Options {
    #[usage(long)]
    window: bool,
    /// Force full replay in the offscreen benchmark.
    #[usage(long)]
    full_replay: bool,
    /// Schedule offscreen frames at the requested refresh cadence.
    #[usage(long)]
    paced: bool,
    /// Maximum outstanding GPU frames in offscreen profiling.
    #[usage(long, default = "1")]
    in_flight: usize,
    /// Save offscreen per-frame timings and work counts as JSON.
    #[usage(long)]
    frame_report: Option<PathBuf>,
    #[usage(long, default = "120")]
    fps: u32,
    #[usage(long, default = "1920")]
    width: u32,
    #[usage(long, default = "1080")]
    height: u32,
    #[usage(long, default = "1")]
    scale: f64,
    #[usage(long, default = "8")]
    seconds: u32,
}

#[derive(serde::Serialize)]
struct ForegroundTiming {
    origin: [f32; 2],
    size: [u32; 2],
    sigma: f32,
    elapsed_ms: f64,
}

#[derive(serde::Serialize)]
struct GpuPassTotal {
    count: u32,
    elapsed_ms: f64,
}

impl From<plico_wgpu::GpuPassTotal> for GpuPassTotal {
    fn from(total: plico_wgpu::GpuPassTotal) -> Self {
        Self {
            count: total.count,
            elapsed_ms: total.elapsed_ms,
        }
    }
}

#[derive(serde::Serialize)]
struct GpuStages {
    frame_ms: f64,
    foreground: Vec<ForegroundTiming>,
    omitted_foreground: u32,
    root_color: GpuPassTotal,
    isolated_color: GpuPassTotal,
    backdrop: Option<GpuPassTotal>,
    root_backdrop_draw: Option<GpuPassTotal>,
    omitted_other: u32,
}

impl From<plico_wgpu::GpuStageSample> for GpuStages {
    fn from(sample: plico_wgpu::GpuStageSample) -> Self {
        Self {
            frame_ms: sample.frame_ms,
            foreground: sample
                .foreground
                .into_iter()
                .map(|layer| ForegroundTiming {
                    origin: layer.origin,
                    size: layer.size,
                    sigma: layer.sigma,
                    elapsed_ms: layer.elapsed_ms,
                })
                .collect(),
            omitted_foreground: sample.omitted_foreground,
            root_color: sample.root_color.into(),
            isolated_color: sample.isolated_color.into(),
            backdrop: sample.backdrop.map(Into::into),
            root_backdrop_draw: sample.root_backdrop_draw.map(Into::into),
            omitted_other: sample.omitted_other,
        }
    }
}

#[derive(serde::Serialize)]
struct FrameSample {
    clock_ms: f64,
    build_ms: f64,
    paint_ms: f64,
    cpu_to_submit_ms: f64,
    completion_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    completion_offset_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deadline_latency_ms: Option<f64>,
    instance_prepare_ms: f64,
    encode_ms: f64,
    queue_ms: f64,
    color_passes: u64,
    layer_color_passes: u64,
    layer_atlas_cleared_pixels: u64,
    backdrop_color_resumes: u64,
    group_color_resumes: u64,
    foreground_filter_pixels: u64,
    foreground_filter_samples: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    gpu_stages: Option<GpuStages>,
    draw_calls: u64,
    occlusion_culled_draws: u64,
    backdrop_copies: u64,
    backdrop_filter_passes: u64,
    backdrop_filter_pixels: u64,
    backdrop_effect_pixels: u64,
}

fn percentiles(mut samples: Vec<f64>) -> [f64; 3] {
    samples.sort_unstable_by(f64::total_cmp);
    [50, 95, 99].map(|p| samples[(samples.len() * p).div_ceil(100) - 1])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse();
    if !(1..=1000).contains(&options.fps)
        || options.in_flight == 0
        || !(1..=120).contains(&options.seconds)
        || !(1..=8192).contains(&options.width)
        || !(1..=8192).contains(&options.height)
        || !options.scale.is_finite()
        || !(0.5..=4.).contains(&options.scale)
    {
        return Err("invalid profile dimensions, scale, sample duration or frame rate".into());
    }
    let mut app = RetainedGallery::default();
    app.shell.navigation.go(Page::LiquidGlassShowcase);
    let viewport = (options.width, options.height);
    if options.window {
        if options.full_replay
            || options.frame_report.is_some()
            || options.paced
            || options.in_flight != 1
        {
            return Err("offscreen profiling options cannot be used with --window".into());
        }
        let mut source = TreeSource::with_clock(app, plico::SystemClock::default());
        start_autoplay(&mut source, &mut TextContext::new(), viewport)?;
        plico_desktop::run_source(
            source,
            plico_desktop::WindowOptions::new()
                .title("Plico Showcase profile")
                .initial_inner_size(options.width, options.height),
        )?;
        return Ok(());
    }
    let _trace = (std::env::var_os("PLICO_TRACE_FILE").is_some()
        || std::env::var_os("RUST_LOG").is_some())
    .then(plico_shell::telemetry::init_tracing);
    let size =
        [options.width, options.height].map(|d| (f64::from(d) * options.scale).round() as u32);
    let mut renderer = pollster::block_on(plico_wgpu::Renderer::new())?;
    let gpu = renderer.external_gpu_context();
    let limit = gpu.device.limits().max_texture_dimension_2d;
    if size.iter().any(|&dimension| dimension > limit) {
        return Err(format!("profile target exceeds GPU texture limit of {limit}").into());
    }
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Showcase profile"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: None,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let destination = target.create_view(&Default::default());
    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(app, clock.clone());
    let mut text = TextContext::new();
    renderer.configure_text(&mut text, options.scale)?;
    start_autoplay(&mut source, &mut text, viewport)?;
    let mut scene = Scene::new();
    let mut cpu = Vec::new();
    let mut completed = Vec::new();
    let mut device = Vec::new();
    let mut skipped = 0;
    let mut backdrop_copies = 0;
    let mut backdrop_prefilter_passes = 0;
    let warmup = options.fps;
    let frames = options.fps * options.seconds;
    let mut frame_report = options
        .frame_report
        .as_ref()
        .map(|_| Vec::with_capacity(frames as usize));
    let deadline_ms = 1000. / f64::from(options.fps);
    let mut queued = (options.paced || options.in_flight > 1)
        .then(|| queued::QueueProfile::new(options.fps, options.in_flight, options.paced));
    for frame in 0..warmup + frames {
        let scheduled = queued
            .as_mut()
            .map(|q| q.begin(&gpu.device, frame))
            .transpose()?;
        clock.set(Duration::from_nanos(
            u64::from(frame) * 1_000_000_000 / u64::from(options.fps),
        ))?;
        let started = Instant::now();
        let (_, build_ms, paint_ms) =
            source.render_frame(&mut scene, &mut text, viewport, options.scale)?;
        let rendered = renderer.render_scene_to_view(
            &scene,
            size,
            source.base_color().components,
            !options.full_replay,
            &destination,
            format,
        )?;
        let submit_ms = started.elapsed().as_secs_f64() * 1_000.;
        // A completed frame is a stricter sample than queue submission. This
        // wait enforces serial work and never maps or copies image pixels.
        if queued.is_none() {
            gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            })?;
        }
        if !rendered {
            skipped += u32::from(frame >= warmup);
            continue;
        }
        let mut sample = None;
        if frame >= warmup {
            cpu.push(submit_ms);
            let completion_ms = started.elapsed().as_secs_f64() * 1_000.;
            if queued.is_none() {
                completed.push(completion_ms);
            }
            let budget = renderer.frame_budget();
            if frame_report.is_some() || queued.is_some() {
                let batches = renderer.batch_stats();
                sample = Some(FrameSample {
                    clock_ms: f64::from(frame) * 1_000. / f64::from(options.fps),
                    build_ms,
                    paint_ms,
                    cpu_to_submit_ms: submit_ms,
                    completion_ms,
                    completion_offset_ms: None,
                    deadline_latency_ms: None,
                    instance_prepare_ms: budget.prepare_ms,
                    encode_ms: budget.encode_ms,
                    queue_ms: budget.submit_ms,
                    color_passes: budget.passes,
                    layer_color_passes: batches.layer_color_passes,
                    layer_atlas_cleared_pixels: batches.layer_atlas_cleared_pixels,
                    backdrop_color_resumes: batches.backdrop_color_resumes,
                    group_color_resumes: batches.group_color_resumes,
                    foreground_filter_pixels: budget.foreground_filter_pixels,
                    foreground_filter_samples: budget.foreground_filter_samples,
                    gpu_stages: if queued.is_some() {
                        None
                    } else {
                        renderer.take_gpu_stage_sample().map(Into::into)
                    },
                    draw_calls: budget.draw_calls,
                    occlusion_culled_draws: batches.occlusion_culled_draws,
                    backdrop_copies: budget.backdrop_copies,
                    backdrop_filter_passes: budget.backdrop_mip_passes,
                    backdrop_filter_pixels: budget.backdrop_filter_pixels,
                    backdrop_effect_pixels: budget.backdrop_effect_pixels,
                });
            }
            backdrop_copies += budget.backdrop_copies;
            backdrop_prefilter_passes += budget.backdrop_mip_passes;
            if queued.is_none()
                && let Some(ms) = budget.gpu_ms
            {
                device.push(ms);
            }
        }
        if let (Some(monitor), Some(scheduled)) = (&mut queued, scheduled) {
            monitor.submitted(&gpu.queue, frame, started, scheduled, sample);
        } else if let (Some(report), Some(sample)) = (&mut frame_report, sample) {
            report.push(sample);
        }
    }
    if let Some(monitor) = queued {
        let (report, peak) = monitor.finish(&gpu.device)?;
        completed.extend(report.iter().map(|sample| sample.completion_ms));
        println!(
            "offscreen pacing {}, peak GPU frames in flight {peak}/{}",
            options.paced, options.in_flight
        );
        queued::print_summary(&report, deadline_ms);
        if frame_report.is_some() {
            frame_report = Some(report);
        }
    }
    if completed.is_empty() {
        return Err("autoplay submitted no frames".into());
    }
    println!(
        "{} ({:?}), {}×{} physical",
        gpu.adapter.name, gpu.adapter.backend, size[0], size[1]
    );
    println!(
        "{} Hz budget {deadline_ms:.3} ms, {frames} samples, {skipped} unchanged",
        options.fps
    );
    let misses = completed.iter().filter(|&&ms| ms > deadline_ms).count();
    if !options.paced && options.in_flight == 1 {
        println!("deadline misses {misses}/{}", completed.len());
    }
    println!("backdrop copies {backdrop_copies}, prefilter passes {backdrop_prefilter_passes}");
    println!("p50/p95/p99 CPU to submit (ms) {:.3?}", percentiles(cpu));
    println!(
        "p50/p95/p99 CPU + GPU completion (ms) {:.3?}",
        percentiles(completed)
    );
    if !device.is_empty() {
        println!(
            "p50/p95/p99 GPU timestamps (ms) {:.3?}",
            percentiles(device)
        );
    }
    if let Some((path, report)) = options.frame_report.zip(frame_report) {
        let mut writer = BufWriter::new(File::create(path)?);
        serde_json::to_writer(&mut writer, &report)?;
        writer.flush()?;
    }
    Ok(())
}

fn start_autoplay(
    source: &mut TreeSource<RetainedGallery>,
    text: &mut TextContext,
    viewport: (u32, u32),
) -> Result<(), Box<dyn std::error::Error>> {
    source.set_semantics_enabled(true);
    source.try_build_frame(text, viewport.0, viewport.1)?;

    dispatch(
        source,
        text,
        &Command::PointerClick {
            role: "checkbox".into(),
            label: "Autoplay animations".into(),
            occurrence: None,
        },
    )?;
    source.set_semantics_enabled(false);
    Ok(())
}
