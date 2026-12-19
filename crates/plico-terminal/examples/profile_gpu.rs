//! Release benchmark for recording and drawing a scrolling terminal.
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    native::run();
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use kurbo::{Affine, Rect};
    use plico_renderer::{PaintContext, Scene, TextContext, Widget};
    use plico_terminal::TerminalWidget;
    use plico_wgpu::Renderer;
    use std::time::Instant;

    #[derive(usage_rs::Cli)]
    struct Options {
        #[usage(long)]
        changing_glyphs: bool,
        #[usage(long, default = "1")]
        glyphs_per_line: u32,
        #[usage(long)]
        rounded_clip: bool,
        /// Burst size, up to a full viewport of distinct lines per paint.
        #[usage(long, default = "1")]
        lines_per_frame: u32,
        #[usage(long)]
        colored_background: bool,
    }

    pub(super) fn run() {
        const SCALE: f64 = 2.;
        let options = Options::parse();
        assert!(
            (1..=12).contains(&options.glyphs_per_line),
            "glyphs per line must be in 1..=12"
        );
        assert!((1..=48).contains(&options.lines_per_frame));
        let size = [1600, 1680];
        let mut widget = TerminalWidget::headless(100, 48);
        widget.set_font_metrics(8.0, 17.5);
        let mut text = TextContext::new();
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let gpu = renderer.external_gpu_context();
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let target = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("terminal scroll probe"),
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
        let line =
            "\x1b[36mcompiling plico-terminal\x1b[0m: processing terminal output 0123456789 abcdef";
        let colored = format!("\x1b[44;97m{line}\x1b[0m");
        let line = if options.colored_background {
            colored.as_str()
        } else {
            line
        };
        for index in 0..48 {
            widget.feed(format!("{index:02} {line}\r\n").as_bytes());
        }
        let mut samples = Vec::new();
        let mut latest = None;
        for index in 0..145 {
            let suffix: String = match (options.changing_glyphs, options.glyphs_per_line) {
                (false, _) => String::new(),
                (true, 1) => char::from_u32(0x410 + index).unwrap().into(),
                (true, count) => (0..count)
                    .map(|column| char::from_u32(0x4e00 + index * count + column).unwrap())
                    .collect(),
            };
            for offset in 0..options.lines_per_frame {
                let sequence = index * options.lines_per_frame + offset;
                widget.feed(format!("\x1b[48;1H{sequence:03} {line}{suffix}\r\n").as_bytes());
            }
            let start = Instant::now();
            let mut cx = PaintContext::new(800., 840., SCALE, &mut text);
            Widget::paint(&mut widget, &mut cx);
            let mut scene = Scene::new();
            if options.rounded_clip {
                let viewport = Rect::new(0., 0., f64::from(size[0]), f64::from(size[1]));
                scene.push_clip_layer(Affine::IDENTITY, &viewport.to_rounded_rect(8. * SCALE));
            }
            scene.append_cached_scene(cx.finish(), Affine::scale(SCALE));
            if options.rounded_clip {
                scene.pop_layer();
            }
            let paint = start.elapsed().as_secs_f64() * 1e3;
            let start = Instant::now();
            let prepared = renderer.prepare_scene(&scene, size).unwrap();
            let prepare = start.elapsed().as_secs_f64() * 1e3;
            let start = Instant::now();
            assert!(
                renderer
                    .render_scene_to_view(&scene, size, [0.; 4], false, &target, format)
                    .unwrap()
            );
            let submit = start.elapsed().as_secs_f64() * 1e3;
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            let complete = start.elapsed().as_secs_f64() * 1e3;
            let gpu_ms = renderer
                .take_gpu_stage_sample()
                .map_or(0., |sample| sample.frame_ms);
            if index >= 25 {
                samples.push([paint, prepare, submit, complete, gpu_ms]);
            }
            if index == 144 {
                latest = Some((scene, prepared.storage_stats().draws));
            }
        }
        let (last_scene, draws) = latest.unwrap();
        let (textures, bytes, uploads, cache_hits) = renderer.image_cache_stats();
        let upload_bytes = renderer.image_upload_bytes();
        let calls = renderer.batch_stats().draw_calls;
        let glyphs = renderer.positioned_glyph_cache_stats();
        let bytes_out = renderer
            .render_scene(&last_scene, size, [0.; 4], false)
            .unwrap();
        let hash = bytes_out.iter().fold(0xcbf29ce484222325u64, |sum, &byte| {
            (sum ^ byte as u64).wrapping_mul(0x100000001b3)
        });
        println!(
            "{}: draws={draws} calls={calls} textures={textures} bytes={bytes} uploads={uploads} upload_bytes={upload_bytes} cache_hits={cache_hits} glyphs={glyphs:?} pixel_hash={hash:016x}",
            renderer.adapter_info().name
        );
        for (i, label) in ["paint", "prepare", "submit", "complete", "GPU bracket"]
            .into_iter()
            .enumerate()
        {
            samples.sort_unstable_by(|a, b| a[i].total_cmp(&b[i]));
            println!(
                "{label}: p50={:.3} ms p95={:.3} ms",
                samples[samples.len() / 2][i],
                samples[samples.len() * 95 / 100][i]
            );
        }
    }
}
