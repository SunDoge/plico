#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[derive(usage_rs::Cli)]
    struct Options {
        #[usage(long)]
        scenario: Option<std::path::PathBuf>,
        /// Show a single registered component preview or variant by slug.
        #[usage(long)]
        component: Option<String>,
        #[usage(long)]
        capture: Option<std::path::PathBuf>,
        /// Export scripted virtual-time frames to H.264 MP4.
        #[usage(long)]
        record: Option<std::path::PathBuf>,
        #[usage(long, default = "60")]
        fps: u32,
        /// Capture repeatedly and keep the last frame after warming caches and pipelines.
        #[usage(long)]
        frames: Option<u32>,
        /// Print renderer timings and counters for the last captured frame.
        #[usage(long)]
        frame_budget: bool,
        /// Draw every wgpu quad class through the general shader for A/B profiles.
        #[usage(long)]
        general_classes: bool,
        /// Keep draws hidden by later opaque rectangles for A/B profiles.
        #[usage(long)]
        no_occlusion_culling: bool,
        /// Shade the transparent interiors of large border-only quads for A/B profiles.
        #[usage(long)]
        no_ring_splitting: bool,
    }
    let options = Options::parse();
    if options.capture.is_some() && options.record.is_some() {
        return Err("--capture and --record are mutually exclusive".into());
    }
    #[cfg(not(any(feature = "desktop", feature = "wgpu")))]
    if options.record.is_some() || options.capture.is_some() || options.scenario.is_some() {
        return Err("scenario capture requires the gallery desktop or wgpu feature".into());
    }
    let component = options
        .component
        .as_deref()
        .map(|slug| {
            gallery::component_preview::ComponentPreview::from_slug(slug)
                .ok_or_else(|| format!("unknown Gallery component {slug:?}"))
        })
        .transpose()?;
    #[cfg(any(feature = "desktop", feature = "wgpu"))]
    let scenario = || -> Result<_, Box<dyn std::error::Error>> {
        let mut scenario = if let Some(path) = &options.scenario {
            plico_desktop::PreviewScenario::<gallery::Gallery>::load(path)?
        } else {
            Default::default()
        };
        if component.is_some() {
            scenario.state.component_preview = component;
        }
        Ok(scenario)
    };
    #[cfg(any(feature = "desktop", feature = "wgpu"))]
    if let Some(output) = options.record {
        let scenario = scenario()?;
        if let Some(view) = tree_preview(&scenario.state) {
            scenario.record_tree_mp4(output, options.fps, |_| view)?;
        } else if let Some(view) = retained_scenario(&scenario.state, options.scenario.is_none()) {
            scenario.record_tree_mp4(output, options.fps, |_| view)?;
        } else {
            scenario.record_mp4(output, options.fps, plico_desktop::NativeApp)?;
        }
        return Ok(());
    }
    #[cfg(any(feature = "desktop", feature = "wgpu"))]
    if let Some(output) = options.capture {
        let mut session = plico_desktop::CaptureSession::default();
        #[cfg(feature = "wgpu")]
        session.force_general_pipelines(options.general_classes);
        #[cfg(feature = "wgpu")]
        session.force_no_occlusion_culling(options.no_occlusion_culling);
        #[cfg(feature = "wgpu")]
        session.force_no_ring_splitting(options.no_ring_splitting);
        let mut captured = None;
        for _ in 0..options.frames.unwrap_or(1).max(1) {
            let scenario = scenario()?;
            captured = Some(if let Some(view) = tree_preview(&scenario.state) {
                scenario.render_tree_in(&mut session, |_| view)?
            } else if let Some(view) =
                retained_scenario(&scenario.state, options.scenario.is_none())
            {
                scenario.render_tree_in(&mut session, |_| view)?
            } else {
                scenario.render_in(&mut session, plico_desktop::NativeApp)?
            });
        }
        captured
            .expect("at least one frame was captured")
            .write_png(output)?;
        if options.frame_budget
            && let Some(budget) = session.last_frame_budget()
        {
            println!("adapter: {}", session.adapter_name().unwrap_or("unknown"));
            println!(
                "frame budget: prepare={:.2}ms upload={:.2}ms encode={:.2}ms submit={:.2}ms wait={:.2}ms gpu={} | {} submits, {} command buffers, {} passes, {} instances, {} draws, {} KiB uploaded | layers={} KiB effects={} KiB backdrop={} KiB/{} copies/{} textures/{} shared/{} mip passes/{} Kpx",
                budget.prepare_ms,
                budget.upload_ms,
                budget.encode_ms,
                budget.submit_ms,
                budget.wait_ms,
                budget
                    .gpu_ms
                    .map_or_else(|| "n/a".to_owned(), |ms| format!("{ms:.2}ms")),
                budget.submissions,
                budget.command_buffers,
                budget.passes,
                budget.instances,
                budget.draw_calls,
                budget.upload_bytes / 1024,
                budget.layer_bytes / 1024,
                budget.effect_bytes / 1024,
                budget.backdrop_bytes / 1024,
                budget.backdrop_copies,
                budget.backdrop_textures,
                budget.backdrop_shared_reads,
                budget.backdrop_mip_passes,
                budget.backdrop_effect_pixels / 1000,
            );
            #[cfg(feature = "wgpu")]
            if let Some(stats) = session.last_batch_stats() {
                println!(
                    "class draws: plain={} fill={} shadow={} glyph={} color-glyph={} image={} general-or-joined={} occlusion-culled={} ring-split={}",
                    stats.plain_draw_calls,
                    stats.fill_draw_calls,
                    stats.shadow_draw_calls,
                    stats.glyph_draw_calls,
                    stats.color_glyph_draw_calls,
                    stats.image_draw_calls,
                    stats.draw_calls.saturating_sub(
                        stats.plain_draw_calls
                            + stats.fill_draw_calls
                            + stats.shadow_draw_calls
                            + stats.glyph_draw_calls
                            + stats.color_glyph_draw_calls
                            + stats.image_draw_calls
                    ),
                    stats.occlusion_culled_draws,
                    stats.ring_split_quads,
                );
            }
        }
        return Ok(());
    }
    let app = gallery::Gallery {
        component_preview: component,
        ..Default::default()
    };
    let source: Box<dyn plico_renderer::FrameSource> = if let Some(view) = tree_preview(&app) {
        Box::new(plico_tree::TreeSource::with_clock(
            view,
            plico::SystemClock::default(),
        ))
    } else if component.is_some_and(|preview| preview.uses_legacy_video()) {
        Box::new(plico_desktop::Source::with_clock(
            plico_desktop::NativeApp(app),
            plico::SystemClock::default(),
        ))
    } else {
        Box::new(plico_tree::TreeSource::with_clock(
            gallery::retained_gallery::RetainedGallery::default(),
            plico::SystemClock::default(),
        ))
    };
    plico_desktop::run_source(
        plico_desktop::ZoomSource::new(source),
        plico_desktop::WindowOptions::new()
            .title("Plico gallery")
            .initial_inner_size(1120, 820)
            .min_inner_size(640, 740),
    )?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn tree_preview(app: &gallery::Gallery) -> Option<gallery::component_preview::PreviewView> {
    let preview = app.component_preview?;
    if preview.uses_legacy_video() {
        return None;
    }
    preview.tree_view(plico_dev::App::theme(app))
}

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "desktop", feature = "wgpu")
))]
fn retained_scenario(
    app: &gallery::Gallery,
    default_scenario: bool,
) -> Option<gallery::retained_gallery::RetainedGallery> {
    let page = app.router.current();
    if app.component_preview.is_some()
        || (!default_scenario
            && !matches!(
                page,
                gallery::Page::MotionWall
                    | gallery::Page::LiquidGlass
                    | gallery::Page::LiquidGlassShowcase
                    | gallery::Page::Patterns
                    | gallery::Page::ComponentBrowser
            ))
    {
        return None;
    }
    let mut view = gallery::retained_gallery::RetainedGallery::default();
    view.shell.navigation.go(page);
    view.shell.navigation.language = app.language;
    view.shell.navigation.compact = app.compact;
    view.shell.navigation.collapsed = app.sidebar_collapsed;
    view.shell.dark = app.dark;
    view.shell.large = app.large;
    view.patterns = app.patterns.clone();
    view.motion_wall = app.motion_wall.clone();
    view.liquid_showcase = app.liquid_showcase.clone();
    Some(view)
}

#[cfg(target_arch = "wasm32")]
fn main() {}
