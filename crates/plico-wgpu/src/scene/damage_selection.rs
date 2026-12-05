//! Damage selection for retained draw streams, including painter scopes.
use super::{Draw, PreparedDraw, PreparedScene, QUAD_BLOCK_LEN, Rect};

impl PreparedScene {
    pub(super) fn append_damage_draws<'a>(
        &'a self,
        regions: &[[u32; 4]],
        selected: &mut Vec<Draw<'a>>,
    ) {
        use crate::renderer::{draw_intersects, rect_intersects_regions};

        let meets = |bounds: &Option<Rect>| {
            bounds.is_none_or(|bounds| rect_intersects_regions(bounds, regions))
        };
        let visible = |draw: &Draw<'_>| draw_intersects(draw, regions);
        // A newly prepared scene may be used just once. Index local draws
        // only after the same snapshot has needed damage selection twice.
        let blocks = (self.draws.len() >= 4 * QUAD_BLOCK_LEN && self.damage_visited.replace(true))
            .then(|| {
                self.damage_blocks
                    .get_or_init(|| self.build_damage_blocks())
                    .as_ref()
            });
        let leading = self.payloads.quads.leading_len();
        if let Some((root, len)) = &self.payloads.quads.leading {
            for (quads, bounds) in root.quads[..*len].chunks(QUAD_BLOCK_LEN).zip(&root.bounds) {
                if meets(bounds) {
                    selected.extend(quads.iter().map(Draw::Quad).filter(visible));
                }
            }
        }

        let mut start = 0;
        let mut inserted = 0;
        // A run's start indexes the combined stream. Convert it once to a
        // point between local draws, keeping masks and painter order intact.
        for run in &self.replay_runs {
            let end = run.start - leading - inserted;
            self.append_local_damage(start..end, blocks, regions, selected);
            if meets(&run.bounds) {
                run.scene.append_damage_draws(regions, selected);
            }
            start = end;
            inserted = run.inserted;
        }
        self.append_local_damage(start..self.draws.len(), blocks, regions, selected);
    }

    fn build_damage_blocks(&self) -> Box<[Option<Rect>]> {
        self.draws
            .chunks(QUAD_BLOCK_LEN)
            .map(|draws| {
                let (bounds, remaining) = self.shared_clip_quad_prefix(draws);
                self.mixed_damage_bounds(bounds, remaining)
            })
            .collect()
    }

    fn shared_clip_quad_prefix<'a>(&self, draws: &'a [PreparedDraw]) -> (Rect, &'a [PreparedDraw]) {
        let Some(PreparedDraw::Quad(first)) = draws.first() else {
            return (Rect::ZERO, draws);
        };
        let clip = self.payloads.quads[*first].clip;
        let clip_rect = clip.map(|clip| super::device_rect(clip).inflate(1., 1.));
        if clip_rect.is_some_and(|rect| !rect.is_finite()) {
            return (Rect::ZERO, draws);
        }
        let mut prefix = 0;
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for draw in draws {
            let PreparedDraw::Quad(slot) = *draw else {
                break;
            };
            let quad = &self.payloads.quads[slot];
            if quad.clip != clip {
                break;
            }
            let [x, y, width, height] = quad.rect;
            let [end_x, end_y] = [x + width, y + height];
            if ![x, y, end_x, end_y].iter().all(|v| v.is_finite()) {
                break;
            }
            left = left.min(x);
            top = top.min(y);
            right = right.max(end_x);
            bottom = bottom.max(end_y);
            prefix += 1;
        }
        if prefix == 0 {
            return (Rect::ZERO, draws);
        }
        // One shared clip can be applied to the union. Keep the same device
        // extents and one-pixel AA margin as individual damage tests.
        let union = Rect::new(left.into(), top.into(), right.into(), bottom.into()).inflate(1., 1.);
        let bounds = clip_rect.map_or(union, |clip| union.intersect(clip));
        (bounds, &draws[prefix..])
    }

    fn mixed_damage_bounds(&self, bounds: Rect, draws: &[PreparedDraw]) -> Option<Rect> {
        draws.iter().try_fold(bounds, |union, draw| {
            let bounds = crate::renderer::draw_damage_bounds(&self.draw_for(draw))?;
            if !bounds.is_finite() {
                return None;
            }
            if bounds.width() <= 0. || bounds.height() <= 0. {
                return Some(union);
            }
            Some(if union.is_zero_area() {
                bounds
            } else {
                union.union(bounds)
            })
        })
    }

    fn append_local_damage<'a>(
        &'a self,
        range: std::ops::Range<usize>,
        blocks: Option<&[Option<Rect>]>,
        regions: &[[u32; 4]],
        selected: &mut Vec<Draw<'a>>,
    ) {
        use crate::renderer::{draw_intersects, rect_intersects_regions};

        let mut append = |draws: &[PreparedDraw]| {
            selected.extend(
                draws
                    .iter()
                    .map(|draw| self.draw_for(draw))
                    .filter(|draw| draw_intersects(draw, regions)),
            );
        };
        let Some(blocks) = blocks else {
            append(&self.draws[range]);
            return;
        };
        let mut start = range.start;
        while start < range.end {
            let block = start / QUAD_BLOCK_LEN;
            let end = ((block + 1) * QUAD_BLOCK_LEN).min(range.end);
            if blocks[block].is_none_or(|bounds| rect_intersects_regions(bounds, regions)) {
                append(&self.draws[start..end]);
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Renderer;
    use kurbo::Affine;
    use peniko::{Color, Fill};
    use plico_renderer::Scene;
    use std::{hint::black_box, time::Instant};

    #[test]
    #[ignore = "manual CPU damage selection benchmark; requires a wgpu adapter to prepare"]
    fn profile_retained_damage_blocks() {
        profile_damage_blocks(false);
    }

    #[test]
    #[ignore = "manual CPU damage-block construction benchmark; requires a wgpu adapter"]
    fn profile_retained_mixed_damage_blocks() {
        profile_damage_blocks(true);
    }

    fn profile_damage_blocks(mixed_clips: bool) {
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 2048., 4096.));
        for row in 0..256 {
            for col in 0..128 {
                let x = f64::from(col) * 16.;
                let y = f64::from(row) * 16.;
                let distinct_clip = mixed_clips && col % 64 == 63;
                if distinct_clip {
                    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(x, y, x + 12., y + 11.));
                }
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(88, 145, 193),
                    None,
                    &Rect::new(x, y, x + 12., y + 12.),
                );
                if distinct_clip {
                    scene.pop_layer();
                }
            }
        }
        scene.pop_layer();
        let prepared = renderer.prepare_scene(&scene, [2048, 4096]).unwrap();
        let mut builds = [Vec::new(), Vec::new()];
        let blocks = prepared.build_damage_blocks();
        assert_eq!(blocks.len(), 512);
        for round in 0..48 {
            for offset in 0..2 {
                let mode = (round % 2) ^ offset;
                let started = Instant::now();
                let result = if mode == 0 {
                    prepared
                        .draws
                        .chunks(QUAD_BLOCK_LEN)
                        .map(|draws| prepared.mixed_damage_bounds(Rect::ZERO, draws))
                        .collect::<Box<[_]>>()
                } else {
                    prepared.build_damage_blocks()
                };
                builds[mode].push(started.elapsed());
                for (current, baseline) in blocks.iter().zip(result.iter()) {
                    match (current, baseline) {
                        (Some(a), Some(b)) if !b.is_zero_area() => {
                            assert!(a.union(*b) == *a);
                        }
                        (Some(_), None) => panic!("index omitted a painter-state command"),
                        _ => {}
                    }
                }
                black_box(result);
            }
        }
        builds
            .iter_mut()
            .for_each(|samples| samples.sort_unstable());
        let mut samples = [Vec::new(), Vec::new()];
        let mut selected = Vec::new();
        for frame in 0..256 {
            let width = 72;
            let y = frame * 16;
            let regions = [[65, y, width, 12], [1050, 4080 - y, width, 12]];
            let mut counts = [0; 2];
            for step in 0..2 {
                let mode = (frame as usize % 2) ^ step;
                selected.clear();
                let started = Instant::now();
                prepared.append_local_damage(
                    0..prepared.draws.len(),
                    (mode == 1).then_some(&blocks),
                    black_box(&regions),
                    &mut selected,
                );
                samples[mode].push(started.elapsed());
                counts[mode] = black_box(selected.len());
            }
            assert_eq!(counts[0], counts[1]);
        }
        samples
            .iter_mut()
            .for_each(|samples| samples.sort_unstable());
        eprintln!(
            "{} draws, index build p50 {:.3?} -> {:.3?} ({} bytes), scan p50={:.3?}; indexed p50={:.3?}",
            prepared.draws.len(),
            builds[0][24],
            builds[1][24],
            std::mem::size_of_val(blocks.as_ref()),
            samples[0][128],
            samples[1][128],
        );
    }

    #[test]
    #[ignore = "manual GPU frame benchmark; not a CI speed threshold"]
    fn profile_retained_damage_submission() {
        let size = [1280, 800];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let gpu = renderer.external_gpu_context();
        eprintln!("adapter={:?}", renderer.adapter_info());
        let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("retained damage profile destination"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let destination = output.create_view(&Default::default());
        let mut body = Scene::new();
        body.push_clip_layer(Affine::IDENTITY, &Rect::new(8., 8., 1272., 792.));
        for row in 0..120 {
            for col in 0..256 {
                let x = f64::from(col) * 5.;
                let y = f64::from(row) * 6.5;
                body.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(84, 128, 171),
                    None,
                    &Rect::new(x, y, x + 3., y + 4.),
                );
            }
        }
        body.pop_layer();
        let frames: Vec<_> = (0..48)
            .map(|frame| {
                let x = 44. + f64::from(frame) * 22.;
                let y = 34. + f64::from(frame % 12) * 46.;
                let mut scene = Scene::new();
                scene.append_cached_scene(body.clone(), Affine::IDENTITY);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgba8(234, 131, 61, 185),
                    None,
                    &Rect::new(x, y, x + 12., y + 11.),
                );
                scene
            })
            .collect();
        let first = renderer.prepare_scene(&frames[0], size).unwrap();
        let retained = first.replay_runs[0].scene.clone();
        assert_eq!(retained.draws.len(), 30_720);

        let mut oracle = pollster::block_on(Renderer::new()).unwrap();
        for indexed in [false, true] {
            renderer.invalidate_scene_damage();
            for frame in &frames[..8] {
                retained.damage_visited.set(indexed);
                let actual = renderer.render_scene(frame, size, [1.; 4], true).unwrap();
                let expected = oracle.render_scene(frame, size, [1.; 4], false).unwrap();
                assert_eq!(actual, expected, "indexed={indexed}");
            }
        }
        assert!(retained.damage_blocks.get().is_some());

        for indexed in [false, true, true, false] {
            let (mut cpu, mut coverage) = (Vec::new(), Vec::new());
            for _ in 0..3 {
                renderer.invalidate_scene_damage();
                for (i, frame) in frames.iter().enumerate() {
                    // On the scan side emulate a snapshot being seen for the
                    // first time, without changing the scene or GPU pipeline.
                    retained.damage_visited.set(indexed);
                    let start = Instant::now();
                    assert!(
                        renderer
                            .render_scene_to_view(frame, size, [1.; 4], true, &destination, format)
                            .unwrap()
                    );
                    let cpu_ms = start.elapsed().as_secs_f64() * 1000.;
                    gpu.device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .unwrap();
                    if i != 0 {
                        cpu.push(cpu_ms);
                        coverage.push(renderer.scene_damage_coverage(size));
                    }
                }
                let last = renderer
                    .prepare_scene(frames.last().unwrap(), size)
                    .unwrap();
                assert!(std::rc::Rc::ptr_eq(&retained, &last.replay_runs[0].scene));
                assert!(retained.damage_visited.get());
            }
            let p = |ms: &mut [f64], i| {
                ms.sort_by(f64::total_cmp);
                ms[ms.len() * i / 100]
            };
            eprintln!(
                "indexed={indexed} n={} cpu_p50={:.3}ms cpu_p95={:.3}ms coverage_p50={:.3}%",
                cpu.len(),
                p(&mut cpu, 50),
                p(&mut cpu, 95),
                p(&mut coverage, 50) * 100.,
            );
        }
    }
}
