//! Time the real GStreamer-to-wgpu path against an offscreen target.
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod desktop {
    use plico_renderer::{FrameSource, GpuContext, Scene, TextContext};
    use plico_tree::prelude::*;
    use plico_video::{GstreamerOptions, GstreamerPlayer, GstreamerState, GstreamerSurface};
    use std::{
        cell::RefCell,
        error::Error,
        path::PathBuf,
        rc::Rc,
        sync::mpsc,
        time::{Duration, Instant},
    };

    #[derive(usage_rs::Cli)]
    struct Options {
        input: PathBuf,
        #[usage(long)]
        nv12: bool,
        #[usage(long, default = "24")]
        warmup: usize,
        #[usage(long, default = "120")]
        frames: usize,
        /// Minimum media-time advance before refreshing the host view.
        #[usage(long, default = "0")]
        progress_update_ms: u64,
    }

    struct Picture {
        size: [u32; 2],
        surface: Rc<RefCell<GstreamerSurface>>,
        declarations: usize,
    }

    impl TreeView for Picture {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            let [width, height] = self.size;
            hosted(&self.surface)
                .size(width as f32, height as f32)
                .show(ui);
        }
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let options = Options::parse();
        if options.frames == 0 {
            return Err("--frames must be positive".into());
        }
        let total_frames = options
            .warmup
            .checked_add(options.frames)
            .ok_or("frame count overflow")?;
        let (wake, wakes) = mpsc::sync_channel(1);
        let player = GstreamerPlayer::open_path(
            options.input,
            GstreamerOptions {
                autoplay: false,
                audio_output: false,
                prefer_nv12: options.nv12,
                ..Default::default()
            },
            move || {
                let _ = wake.try_send(());
            },
        )?;
        let mut last = None;
        let (size, _) = next_frame(&player, &wakes, &mut last, options.nv12)?;
        let surface = player
            .surface()
            .with_progress_interval(Duration::from_millis(options.progress_update_ms));
        let mut source = TreeSource::new(Picture {
            size,
            surface: Rc::new(RefCell::new(surface)),
            declarations: 0,
        });
        let mut renderer = pollster::block_on(plico_wgpu::Renderer::new())?;
        let gpu = renderer.external_gpu_context();
        source.set_gpu_context(Some(GpuContext::new("wgpu", gpu.clone())));
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let destination = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Video profile"),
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
            })
            .create_view(&Default::default());
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        source.prepare_layout(&mut text, size[0], size[1]).unwrap();
        let mut samples = Vec::with_capacity(options.frames);
        let mut media_times = Vec::with_capacity(options.frames);
        let mut gpu_samples = Vec::new();
        let mut declarations_before_samples = 0;

        player.play();
        for index in 0..total_frames {
            let (frame_size, timestamp) = next_frame(&player, &wakes, &mut last, options.nv12)?;
            if frame_size != size {
                return Err("video dimensions changed during profile".into());
            }
            if index == options.warmup {
                declarations_before_samples = source.view().declarations;
            }
            let start = Instant::now();
            source.poll_async();
            let media_poll = millis(start.elapsed());
            let (_, build, encode) =
                source.render_frame(&mut scene, &mut text, (size[0], size[1]), 1.)?;
            if !renderer.render_scene_to_view(&scene, size, [0.; 4], true, &destination, format)? {
                return Err("a new video frame produced no submission".into());
            }
            let submit = millis(start.elapsed());
            gpu.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            })?;
            let complete = millis(start.elapsed());
            if index >= options.warmup {
                samples.push([build, media_poll, encode, submit, complete]);
                media_times.push(timestamp);
                if let Some(sample) = renderer.take_gpu_stage_sample() {
                    gpu_samples.push(sample.frame_ms);
                }
            }
        }
        player.close();
        println!(
            "Host declarations during samples: {}",
            source.view().declarations - declarations_before_samples,
        );
        println!(
            "{} · {} · {}×{} · {} frames, timestamps {:?} through {:?} · {} RGBA image uploads, {} RGBA image bindings created",
            renderer.adapter_info().name,
            if options.nv12 { "NV12" } else { "RGBA" },
            size[0],
            size[1],
            samples.len(),
            media_times[0],
            media_times.last().unwrap(),
            renderer.image_cache_stats().2,
            renderer.image_binding_stats().1,
        );
        for (stage, name) in [
            "build",
            "media poll",
            "scene",
            "CPU to submit",
            "submit complete",
        ]
        .into_iter()
        .enumerate()
        {
            samples.sort_unstable_by(|a, b| a[stage].total_cmp(&b[stage]));
            println!(
                "{name:14} p50 {:.3} ms, p95 {:.3} ms",
                samples[samples.len() / 2][stage],
                samples[samples.len() * 95 / 100][stage],
            );
        }
        if !gpu_samples.is_empty() {
            gpu_samples.sort_unstable_by(f64::total_cmp);
            println!(
                "GPU bracket    p50 {:.3} ms, p95 {:.3} ms ({} timestamps)",
                gpu_samples[gpu_samples.len() / 2],
                gpu_samples[gpu_samples.len() * 95 / 100],
                gpu_samples.len()
            );
        }
        Ok(())
    }

    fn next_frame(
        player: &GstreamerPlayer,
        wakes: &mpsc::Receiver<()>,
        last: &mut Option<Duration>,
        nv12: bool,
    ) -> Result<([u32; 2], Duration), Box<dyn Error>> {
        let started = Instant::now();
        loop {
            let snapshot = player.snapshot();
            if let Some(error) = snapshot.error {
                return Err(error.into());
            }
            let picture = if nv12 {
                if snapshot.frame.is_some() {
                    return Err("source fell back to RGBA in the NV12 profile".into());
                }
                snapshot
                    .nv12_frame
                    .map(|frame| (frame.dimensions(), frame.timestamp))
            } else {
                snapshot
                    .frame
                    .map(|frame| (frame.image.dimensions(), frame.timestamp))
            };
            if let Some((size, Some(timestamp))) = picture
                && Some(timestamp) != *last
            {
                *last = Some(timestamp);
                return Ok((size, timestamp));
            }
            if snapshot.state == GstreamerState::Ended {
                return Err("clip ended before collecting all requested frames".into());
            }
            wakes.recv_timeout(Duration::from_secs(5).saturating_sub(started.elapsed()))?;
        }
    }

    fn millis(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1_000.
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    desktop::run()
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn main() {}
