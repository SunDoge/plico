//! Compare preserving the overlapping viewport pixels with replay and tile caches.
use super::scroll_tile_profile::{BACKGROUND, Mode, Tiles, content, replay};
use super::{DrawSource, Renderer};
use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::Scene;
use std::time::Instant;

#[path = "scroll_shift_profile/horizontal.rs"]
mod horizontal;

#[derive(Default)]
struct Shift {
    previous: Option<f64>,
    scratch: Option<wgpu::Texture>,
    reused: usize,
}

impl Shift {
    // One immutable, opaque scrollport per experiment. Caller always submits
    // the encoded frame before recording another sample.
    fn encode(
        &mut self,
        renderer: &mut Renderer,
        clip: Rect,
        offset: f64,
        size: [u32; 2],
        scene_for: impl FnOnce(Rect) -> Scene,
    ) -> wgpu::CommandEncoder {
        let previous = self.previous.replace(offset);
        let Some(delta) = previous
            .map(|value| offset - value)
            .filter(|delta| *delta != 0. && delta.fract() == 0. && delta.abs() < clip.height())
        else {
            let scene = replay(&scene_for(clip), clip, offset);
            return renderer
                .encode_scene_for_profile(&scene, size, false)
                .unwrap()
                .unwrap();
        };

        let exposed = if delta > 0. { clip.y1 - delta } else { clip.y0 };
        let area = [
            clip.x0 as u32,
            exposed as u32,
            clip.width() as u32,
            delta.abs() as u32,
        ];
        let strip = Rect::new(clip.x0, exposed, clip.x1, exposed + delta.abs());
        let scene = replay(&scene_for(strip), clip, offset);
        let prepared = renderer.prepare_scene(&scene, size).unwrap();
        let encoder = renderer
            .encode_frame_regions(
                DrawSource::Prepared(&prepared),
                size,
                BACKGROUND,
                0.,
                Some(&[area]),
            )
            .unwrap();

        let scratch = self.scratch.get_or_insert_with(|| {
            renderer.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scroll overlap scratch"),
                size: extent(clip.width(), clip.height()),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                #[cfg(not(plico_wgpu_30))]
                texture_binding_view_dimension: None,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        let target = &renderer.target.as_ref().unwrap().texture;
        let mut shift = renderer.device.create_command_encoder(&Default::default());
        let overlap = extent(clip.width(), clip.height() - delta.abs());
        shift.copy_texture_to_texture(
            at(target, clip.x0, clip.y0 + delta.max(0.)),
            at(scratch, 0., 0.),
            overlap,
        );
        shift.copy_texture_to_texture(
            at(scratch, 0., 0.),
            at(target, clip.x0, clip.y0 + (-delta).max(0.)),
            overlap,
        );
        renderer.frame_prefix_commands.insert(0, shift.finish());
        self.reused += 1;
        encoder
    }
}

fn extent(width: f64, height: f64) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    }
}

fn at(texture: &wgpu::Texture, x: f64, y: f64) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d {
            x: x as u32,
            y: y as u32,
            z: 0,
        },
        aspect: wgpu::TextureAspect::All,
    }
}

#[test]
#[ignore = "GPU viewport shift comparison; requires an adapter"]
fn scroll_shift_matches_replay() {
    let mut direct = pollster::block_on(Renderer::new()).unwrap();
    let mut cached = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1., 1.25, 2.] {
        let size = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(10., 130., f64::from(size[0] - 10), f64::from(size[1] - 10));
        let body = content(scale);
        let mut shift = Shift::default();
        // Scroll both ways within a phase, then change phase and jump past the viewport.
        for offset in [0., 4., 8., 4., 4.25, 7.25, 10.75, 6.75, 2400.75, 2399.75] {
            let expected = direct
                .render_scene(&replay(&body, clip, offset), size, BACKGROUND, false)
                .unwrap();
            let encoder = shift.encode(&mut cached, clip, offset, size, |_| body.clone());
            let actual = cached.read_frame(encoder, size).unwrap();
            assert!(actual == expected, "scale {scale}, offset {offset}");
        }
        assert_eq!(shift.reused, 6);
    }
}

#[test]
#[ignore = "manual hardware comparison; not a CI speed threshold"]
fn profile_scroll_shift_replay() {
    profile(false);
}

struct DenseRows {
    scale: f64,
    rows: Vec<Scene>,
}

impl DenseRows {
    fn scene(&self, clip: Option<Rect>) -> Scene {
        let mut scene = Scene::new();
        for (index, row) in self.rows.iter().enumerate() {
            // Allow a conservative margin for the cards' shadows.
            let top = index as f64 * 48. * self.scale;
            let reach = 12. * self.scale;
            if clip.is_some_and(|clip| {
                top >= clip.y1 + reach || top + 48. * self.scale <= clip.y0 - reach
            }) {
                continue;
            }
            scene.append_cached_scene(row.clone(), Affine::scale(self.scale));
        }
        scene
    }
}

fn dense_rows(scale: f64) -> DenseRows {
    let mut rows = Vec::new();
    for row in 0..96 {
        let mut body = Scene::new();
        let y = f64::from(row) * 48.;
        for col in 0..5 {
            let x = f64::from(col) * 256.;
            let card = Rect::new(x + 8., y + 4., x + 248., y + 44.);
            body.draw_box_shadow(
                Affine::IDENTITY,
                card + kurbo::Vec2::new(0., 2.),
                Color::from_rgba8(22, 39, 65, 90),
                4.,
                2.,
            );
            body.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(237, 243, 250),
                None,
                &card.to_rounded_rect(4.),
            );
            super::damage_profile::label(
                &mut body,
                format!("Task {row:02}/{col} · 渲染"),
                x + 16.,
                y + 8.,
            );
            super::damage_profile::label(
                &mut body,
                format!("GPU {:.1} ms · 更新", f64::from(row + col) / 3.),
                x + 16.,
                y + 23.,
            );
        }
        rows.push(body);
    }
    DenseRows { scale, rows }
}

#[test]
#[ignore = "GPU viewport row culling comparison; requires an adapter"]
fn scroll_dense_culling_matches_replay() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut cached = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1.25, 2.] {
        let rows = dense_rows(scale);
        let body = rows.scene(None);
        let mut tiles = Tiles::new(body.clone());
        let mut shift = Shift::default();
        let size = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(0., 130., f64::from(size[0]), f64::from(size[1] - 10));
        for offset in [0.25, 3.25, 33.5, 37.5, 600.5, 650.5] {
            let expected = renderer
                .render_scene(&replay(&body, clip, offset), size, BACKGROUND, false)
                .unwrap();
            let visible = rows.scene(Some(clip + kurbo::Vec2::new(0., offset)));
            let clipped = renderer
                .render_scene(&replay(&visible, clip, offset), size, BACKGROUND, false)
                .unwrap();
            assert!(
                expected == clipped,
                "culling at scale {scale}, offset {offset}"
            );
            let encoder = shift.encode(&mut cached, clip, offset, size, |area| {
                rows.scene(Some(area + kurbo::Vec2::new(0., offset)))
            });
            assert!(
                expected == cached.read_frame(encoder, size).unwrap(),
                "shift at scale {scale}, offset {offset}"
            );
            let encoder = Mode::Copy.encode(&mut renderer, &mut tiles, clip, offset, size);
            let actual = renderer.read_frame(encoder, size).unwrap();
            let different: Vec<_> = expected
                .as_chunks::<4>()
                .0
                .iter()
                .zip(actual.as_chunks::<4>().0)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .collect();
            assert!(
                different.is_empty(),
                "tiles at scale {scale}, offset {offset}, {} differing pixels, first {:?}",
                different.len(),
                different.first().map(|(p, colors)| (
                    p % size[0] as usize,
                    p / size[0] as usize,
                    colors
                ))
            );
        }
    }
}

#[test]
#[ignore = "manual hardware comparison on dense scroll content"]
fn profile_dense_scroll() {
    profile(true);
}

fn profile(dense: bool) {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("scroll_adapter={:?}", renderer.adapter_info());
    let timer = super::damage_profile::Timer::new(&renderer.device);
    for scale in [1.25, 2.] {
        let size = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(0., 130., f64::from(size[0]), f64::from(size[1] - 10));
        let rows = dense.then(|| dense_rows(scale));
        let body = rows
            .as_ref()
            .map_or_else(|| content(scale), |rows| rows.scene(None));
        enum Trial {
            Replay,
            Tiles,
            Shift,
            Cull,
        }
        let modes = [Trial::Replay, Trial::Cull, Trial::Tiles, Trial::Shift];
        for mode in modes.iter().chain(modes.iter().rev()) {
            if matches!(mode, Trial::Cull) && rows.is_none() {
                continue;
            }
            let mut tiles = Tiles::new(body.clone());
            let mut shift = Shift::default();
            let mut cpu = Vec::new();
            let mut gpu = Vec::new();
            for frame in 0..128 {
                let offset = f64::from(frame % 32) * 3. + 0.25;
                let start = Instant::now();
                let encoder = match mode {
                    Trial::Replay => {
                        Mode::Replay.encode(&mut renderer, &mut tiles, clip, offset, size)
                    }
                    Trial::Tiles => {
                        Mode::Copy.encode(&mut renderer, &mut tiles, clip, offset, size)
                    }
                    Trial::Shift => shift.encode(&mut renderer, clip, offset, size, |area| {
                        rows.as_ref().map_or_else(
                            || body.clone(),
                            |rows| rows.scene(Some(area + kurbo::Vec2::new(0., offset))),
                        )
                    }),
                    Trial::Cull => {
                        let visible = rows
                            .as_ref()
                            .unwrap()
                            .scene(Some(clip + kurbo::Vec2::new(0., offset)));
                        let scene = replay(&visible, clip, offset);
                        renderer
                            .encode_scene_for_profile(&scene, size, false)
                            .unwrap()
                            .unwrap()
                    }
                };
                let prefix = timer.stamp(&renderer.device, 0);
                let suffix = timer.stamp(&renderer.device, 1);
                let copies = std::mem::take(&mut renderer.frame_prefix_commands);
                renderer.queue.submit(
                    std::iter::once(prefix.finish())
                        .chain(copies)
                        .chain([encoder.finish(), suffix.finish()]),
                );
                let cpu_ms = start.elapsed().as_secs_f64() * 1e3;
                let gpu_ms = timer.read_ms(&renderer);
                if frame >= 32 {
                    cpu.push(cpu_ms);
                    gpu.push(gpu_ms);
                }
            }
            let p = super::damage_profile::percentile;
            let mode = match mode {
                Trial::Replay => "replay",
                Trial::Tiles => "tiles",
                Trial::Shift => "shift",
                Trial::Cull => "cull",
            };
            eprintln!(
                "scroll scale={scale} mode={mode} cpu_p50={:.3} cpu_p95={:.3} gpu_p50={:.3} gpu_p95={:.3} reused={}",
                p(&mut cpu, 50),
                p(&mut cpu, 95),
                p(&mut gpu, 50),
                p(&mut gpu, 95),
                shift.reused,
            );
        }
    }
}

#[test]
#[ignore = "manual GPU comparison through the production frame planner and submit path"]
fn profile_integrated_scroll_reuse() {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("integrated scroll adapter={:?}", renderer.adapter_info());
    for scale in [1.25, 2.] {
        let size = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(0., 130., f64::from(size[0]), f64::from(size[1] - 10));
        let destination = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("integrated scroll presentation target"),
            size: extent(f64::from(size[0]), f64::from(size[1])),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let destination = destination.create_view(&Default::default());
        for dense in [false, true] {
            let body = if dense {
                // Retain the rows in the viewport or revealed over this run.
                dense_rows(scale).scene(Some(Rect::new(clip.x0, clip.y0, clip.x1, clip.y1 + 94.)))
            } else {
                content(scale)
            };
            let frames: Vec<_> = (0..32)
                .map(|frame| replay(&body, clip, f64::from(frame) * 3. + 0.25))
                .collect();
            profile_production_frames(
                &mut renderer,
                &frames,
                size,
                &destination,
                &format!("retained scale={scale} dense={dense}"),
                Some(96),
            );
        }
    }
}

#[test]
#[ignore = "manual GPU comparison of frames generated by ordinary Plico layout"]
fn profile_layout_scroll_reuse() {
    use crate::scene::scroll_reuse_tests::wheel;
    use plico::prelude::*;
    use plico_renderer::{FrameSource, TextContext};
    use plico_runtime::{HostView, Source};

    struct Cards {
        columns: u32,
    }
    impl HostView for Cards {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(1280.)
                .height(800.)
                .scroll_y(true)
                .children(|cx| {
                    column(cx).gap(6.).height(2200.).shrink(0.).children(|cx| {
                        for row_index in 0..38 {
                            row(cx)
                                .key(u64::from(row_index))
                                .height(48.)
                                .shrink(0.)
                                .gap(6.)
                                .children(|cx| {
                                    for col in 0..self.columns {
                                        row(cx)
                                            .key(u64::from(col))
                                            .width(1230. / self.columns as f32 - 6.)
                                            .height(44.)
                                            .radius(12.)
                                            .background(Color::Literal(
                                                0x364570 + (row_index + col) % 25,
                                            ))
                                            .end();
                                    }
                                });
                        }
                    });
                });
        }
    }

    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("layout scroll adapter={:?}", renderer.adapter_info());
    for scale in [1.25, 2.] {
        let size = [(1280. * scale) as u32, (800. * scale) as u32];
        let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("layout scroll presentation target"),
            size: extent(f64::from(size[0]), f64::from(size[1])),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let destination = texture.create_view(&Default::default());
        for columns in [2, 16] {
            let mut source = Source::new(Cards { columns });
            let mut text = TextContext::new();
            let mut scene = Scene::new();
            source
                .render_frame(&mut scene, &mut text, (1280, 800), scale)
                .unwrap();
            let mut frames = Vec::with_capacity(32);
            for delta in [4.; 16].into_iter().chain([-4.; 16]) {
                source.handle_event(wheel(delta));
                source
                    .render_frame(&mut scene, &mut text, (1280, 800), scale)
                    .unwrap();
                frames.push(scene.clone());
            }
            profile_production_frames(
                &mut renderer,
                &frames,
                size,
                &destination,
                &format!("layout scale={scale} columns={columns}"),
                None,
            );
        }
    }
}

fn profile_production_frames(
    renderer: &mut Renderer,
    frames: &[Scene],
    size: [u32; 2],
    destination: &wgpu::TextureView,
    label: &str,
    expected_reuse: Option<usize>,
) {
    let p = super::damage_profile::percentile;
    for enabled in [false, true, true, false] {
        renderer.scroll_reuse.enabled = enabled;
        renderer.invalidate_scene_damage();
        let mut cpu = Vec::new();
        let mut gpu = Vec::new();
        let mut reused = 0;
        for frame in 0..128 {
            let start = Instant::now();
            let changed = renderer
                .render_scene_to_view(
                    &frames[frame % frames.len()],
                    size,
                    BACKGROUND,
                    true,
                    destination,
                    wgpu::TextureFormat::Rgba8Unorm,
                )
                .unwrap();
            let elapsed = start.elapsed().as_secs_f64() * 1e3;
            assert!(changed);
            renderer
                .device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            renderer.poll_gpu_budget();
            if frame >= 32 {
                cpu.push(elapsed);
                gpu.push(renderer.frame_budget().gpu_ms.unwrap());
                reused += usize::from(renderer.batch_stats().scroll_copy_pixels > 0);
            }
        }
        if !enabled {
            assert_eq!(reused, 0);
        } else if let Some(expected) = expected_reuse {
            assert_eq!(reused, expected);
        } else {
            assert!(reused > 0, "no scroll reuse for {label}");
        }
        eprintln!(
            "integrated {label} shift={enabled} cpu_p50={:.3} cpu_p95={:.3} gpu_p50={:.3} gpu_p95={:.3} reused={reused}",
            p(&mut cpu, 50),
            p(&mut cpu, 95),
            p(&mut gpu, 50),
            p(&mut gpu, 95),
        );
    }
}
