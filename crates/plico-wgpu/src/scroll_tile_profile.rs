//! GPU scroll tile experiment using the same Scene raster and image compositing as a window.
//! Reference: Longbridge GPUI Fast 9eae254, scroll-layers.md and gpui_wgpu fast/layers (Apache-2.0).
use super::Renderer;
use kurbo::{Affine, Rect};
use plico_renderer::{ExternalSurface, Scene};
use std::{num::NonZeroUsize, sync::Arc, time::Instant};

const TILE: i32 = 512;
const SIZE: [u32; 2] = [TILE as u32; 2];
const HALO: u32 = 16;
const RASTER_SIZE: [u32; 2] = [TILE as u32 + 2 * HALO; 2];
const CACHE_TILES: usize = 64;
pub(super) const BACKGROUND: [f32; 4] = [1.; 4];

pub(super) struct Tiles {
    pub(super) content: Scene,
    textures: lru::LruCache<(i32, i32, u64), ExternalSurface>,
    rasterized: usize,
    last_offset: Option<f64>,
}

impl Tiles {
    pub(super) fn new(content: Scene) -> Self {
        Self {
            content,
            textures: lru::LruCache::new(NonZeroUsize::new(CACHE_TILES).unwrap()),
            rasterized: 0,
            last_offset: None,
        }
    }

    fn visible(
        &mut self,
        renderer: &mut Renderer,
        clip: Rect,
        offset: f64,
    ) -> Vec<(Rect, ExternalSurface)> {
        let position = offset.floor();
        // Fractional scroll must not resample text or AA rasterized at another phase.
        let phase = offset - position;
        let mut visible = Vec::new();
        for row in ((clip.y0 + position) as i32).div_euclid(TILE)
            ..=((clip.y1 + position) as i32 - 1).div_euclid(TILE)
        {
            for col in (clip.x0 as i32).div_euclid(TILE)..=(clip.x1 as i32 - 1).div_euclid(TILE) {
                let x = f64::from(col * TILE);
                let y = f64::from(row * TILE);
                let key = (col, row, phase.to_bits());
                let surface = if let Some(hit) = self.textures.get(&key) {
                    hit.clone()
                } else {
                    let mut tile = Scene::new();
                    tile.append_cached_scene(
                        self.content.clone(),
                        Affine::translate((f64::from(HALO) - x, f64::from(HALO) - y - phase)),
                    );
                    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("scroll tile"),
                        size: wgpu::Extent3d {
                            width: SIZE[0],
                            height: SIZE[1],
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        #[cfg(not(plico_wgpu_30))]
                        texture_binding_view_dimension: None,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::COPY_DST
                            | wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                    });
                    let mut encoder = renderer
                        .encode_scene_for_profile(&tile, RASTER_SIZE, false)
                        .unwrap()
                        .unwrap();
                    let source = &renderer.target.as_ref().unwrap().texture;
                    // Render a halo on all sides: a shadow can have ink inside
                    // the tile even if its geometry begins on the next tile.
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: source,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: HALO,
                                y: HALO,
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: SIZE[0],
                            height: SIZE[1],
                            depth_or_array_layers: 1,
                        },
                    );
                    renderer.submit_frame_commands(encoder).unwrap();
                    self.rasterized += 1;
                    let surface = ExternalSurface::new(
                        self.rasterized as u64,
                        0,
                        SIZE,
                        "wgpu",
                        Arc::new(crate::ExternalTexture::new(texture, SIZE)),
                    );
                    self.textures.put(key, surface.clone());
                    surface
                };
                let y = y - position;
                let edge = f64::from(TILE);
                visible.push((Rect::new(x, y, x + edge, y + edge), surface));
            }
        }
        visible
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Mode {
    Replay,
    Composite,
    Copy,
    Adaptive,
}

impl Mode {
    pub(super) fn encode(
        self,
        renderer: &mut Renderer,
        tiles: &mut Tiles,
        clip: Rect,
        offset: f64,
        target: [u32; 2],
    ) -> wgpu::CommandEncoder {
        let scene = match self {
            Self::Adaptive => {
                let previous = tiles.last_offset.replace(offset);
                let stable_phase = previous.is_some_and(|previous| {
                    previous != offset && previous - previous.floor() == offset - offset.floor()
                });
                let mode = if stable_phase {
                    Self::Copy
                } else {
                    Self::Replay
                };
                return mode.encode(renderer, tiles, clip, offset, target);
            }
            Self::Replay => replay(&tiles.content, clip, offset),
            Self::Composite => {
                let mut scene = Scene::new();
                let visible = tiles.visible(renderer, clip, offset);
                scene.push_clip_layer(Affine::IDENTITY, &clip);
                for (rect, surface) in visible {
                    scene.draw_external_surface(surface, Affine::translate((rect.x0, rect.y0)), 1.);
                }
                scene.pop_layer();
                scene
            }
            Self::Copy => {
                let visible = tiles.visible(renderer, clip, offset);
                let mut encoder = renderer
                    .encode_scene_for_profile(&Scene::new(), target, false)
                    .unwrap()
                    .unwrap();
                let destination = &renderer.target.as_ref().unwrap().texture;
                for (rect, surface) in visible {
                    let visible = rect.intersect(clip);
                    let source = surface
                        .downcast_ref::<crate::ExternalTexture>()
                        .unwrap()
                        .texture();
                    let copy = |texture, x, y| wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: x as u32,
                            y: y as u32,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    };
                    encoder.copy_texture_to_texture(
                        copy(source, visible.x0 - rect.x0, visible.y0 - rect.y0),
                        copy(destination, visible.x0, visible.y0),
                        wgpu::Extent3d {
                            width: visible.width() as u32,
                            height: visible.height() as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                return encoder;
            }
        };
        renderer
            .encode_scene_for_profile(&scene, target, false)
            .unwrap()
            .unwrap()
    }
}

pub(super) fn replay(content: &Scene, clip: Rect, offset: f64) -> Scene {
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &clip);
    scene.append_cached_scene(content.clone(), Affine::translate((0., -offset)));
    scene.pop_layer();
    scene
}

pub(super) fn content(scale: f64) -> Scene {
    let body = super::damage_profile::dashboard_body();
    let mut scene = Scene::new();
    scene.append_cached_scene(body, Affine::scale(scale));
    scene
}

#[test]
#[ignore = "GPU scroll tile comparison; requires an adapter"]
fn scroll_tiles_match_replay_at_integer_and_fractional_offsets() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    eprintln!("scroll_adapter={:?}", renderer.adapter_info());
    for scale in [1., 1.25, 2.] {
        let target = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(0., 130., f64::from(target[0]), f64::from(target[1] - 10));
        let mut tiles = Tiles::new(content(scale));
        for offset in [0., 4., 800., 803., 3.25, 7.25, 10.75, 4., 3.25] {
            let baseline = replay(&tiles.content, clip, offset);
            let expected = renderer
                .render_scene(&baseline, target, BACKGROUND, false)
                .unwrap();
            for mode in [Mode::Composite, Mode::Copy] {
                let encoder = mode.encode(&mut renderer, &mut tiles, clip, offset, target);
                let actual = renderer.read_frame(encoder, target).unwrap();
                let pixel = actual
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(expected.as_chunks::<4>().0)
                    .position(|(a, b)| a != b);
                assert!(
                    pixel.is_none(),
                    "scale {scale}, offset {offset}, {mode:?}, pixel {:?}",
                    pixel.map(|p| (
                        p % target[0] as usize,
                        p / target[0] as usize,
                        &actual[p * 4..p * 4 + 4],
                        &expected[p * 4..p * 4 + 4]
                    )),
                );
            }
        }
        let before = tiles.rasterized;
        for offset in [3., 4., 5., 4., 3.] {
            tiles.visible(&mut renderer, clip, offset);
        }
        assert_eq!(tiles.rasterized, before);
        assert!(tiles.textures.len() <= CACHE_TILES);
    }
}

#[test]
#[ignore = "manual hardware comparison; not a CI speed threshold"]
fn profile_scroll_tile_replay() {
    let instance = wgpu::Instance::new(crate::instance_descriptor());
    let mut renderer = pollster::block_on(Renderer::new_compatible(&instance, None, true)).unwrap();
    eprintln!("scroll_adapter={:?}", renderer.adapter_info());
    let timer = super::damage_profile::Timer::new(&renderer.device);
    for scale in [1., 1.25, 2.] {
        let target = [(1280. * scale) as u32, (800. * scale) as u32];
        let clip = Rect::new(0., 130., f64::from(target[0]), f64::from(target[1] - 10));
        for mode in [
            Mode::Replay,
            Mode::Composite,
            Mode::Copy,
            Mode::Copy,
            Mode::Composite,
            Mode::Replay,
        ] {
            let mut tiles = Tiles::new(content(scale));
            let mut cpu = Vec::new();
            let mut gpu = Vec::new();
            let mut draws = 0;
            let mut rasterized_after_warmup = 0;
            // In the timed loop the small offset range stays within warm tiles.
            // Miss costs are separate from this warm-cache comparison.
            for frame in 0..128 {
                let offset = f64::from(frame % 32) * 3. + 0.25;
                let start = Instant::now();
                let encoder = mode.encode(&mut renderer, &mut tiles, clip, offset, target);
                let prefix = timer.stamp(&renderer.device, 0);
                let suffix = timer.stamp(&renderer.device, 1);
                renderer
                    .queue
                    .submit([prefix.finish(), encoder.finish(), suffix.finish()]);
                let cpu_ms = start.elapsed().as_secs_f64() * 1e3;
                let gpu_ms = timer.read_ms(&renderer);
                if frame == 31 {
                    rasterized_after_warmup = tiles.rasterized;
                }
                if frame >= 32 {
                    cpu.push(cpu_ms);
                    gpu.push(gpu_ms);
                    draws += renderer.batch_stats().draw_calls;
                }
            }
            assert_eq!(rasterized_after_warmup, tiles.rasterized);
            let p = super::damage_profile::percentile;
            eprintln!(
                "scale={scale} mode={mode:?} cpu_p50={:.3} cpu_p95={:.3} gpu_p50={:.3} gpu_p95={:.3} draws/frame={:.1} rasterized={} cache_bytes={}",
                p(&mut cpu, 50),
                p(&mut cpu, 95),
                p(&mut gpu, 50),
                p(&mut gpu, 95),
                draws as f64 / 96.,
                tiles.rasterized,
                tiles.textures.len() * TILE as usize * TILE as usize * 4,
            );
        }
    }
}

#[test]
#[ignore = "manual hardware comparison of scroll raster phases"]
fn profile_changing_scroll_tile_phases() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    eprintln!("scroll_adapter={:?}", renderer.adapter_info());
    let target = [1600, 1000];
    let clip = Rect::new(0., 130., 1600., 990.);
    for mode in [
        Mode::Replay,
        Mode::Copy,
        Mode::Adaptive,
        Mode::Adaptive,
        Mode::Copy,
        Mode::Replay,
    ] {
        let mut tiles = Tiles::new(content(1.25));
        let mut complete = Vec::new();
        for frame in 0..40 {
            let offset = f64::from(frame) * 3.03125;
            let start = Instant::now();
            let encoder = mode.encode(&mut renderer, &mut tiles, clip, offset, target);
            let submission = renderer.submit_frame_commands(encoder).unwrap();
            renderer
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: submission,
                    timeout: Some(std::time::Duration::from_secs(1)),
                })
                .unwrap();
            if frame >= 8 {
                complete.push(start.elapsed().as_secs_f64() * 1e3);
            }
        }
        let p = super::damage_profile::percentile;
        if matches!(mode, Mode::Adaptive) {
            assert_eq!(tiles.rasterized, 0);
        }
        eprintln!(
            "changing phases mode={mode:?} complete_p50={:.3} complete_p95={:.3} rasterized={} cache_bytes={}",
            p(&mut complete, 50),
            p(&mut complete, 95),
            tiles.rasterized,
            tiles.textures.len() * TILE as usize * TILE as usize * 4,
        );
    }
}
