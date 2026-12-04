//! Same-stage snapshots with independent read regions.
use kurbo::Rect;
#[derive(Clone, Copy, Debug)]
pub(crate) struct Request {
    pub instance: usize,
    pub region: [u32; 4],
    pub levels: u32,
    pub gaussian: Option<crate::backdrop_gaussian::Request>,
}
#[derive(Default)]
pub(crate) struct Plan {
    pub groups: Vec<Vec<Request>>,
    members: Vec<(usize, (usize, usize))>,
}
impl Plan {
    pub fn member(&self, instance: usize) -> Option<(usize, usize)> {
        let index = self
            .members
            .binary_search_by_key(&instance, |&(member, _)| member)
            .ok()?;
        Some(self.members[index].1)
    }

    /// Requests are ordered by instance index and have nonempty input regions.
    /// The callback returns a nonempty conservative bound for a possible write.
    pub fn new(requests: &[Request], write_bounds: impl Fn(usize) -> Option<Rect>) -> Self {
        if requests.len() < 2 {
            return Self::default();
        }
        let mut result = Self::default();
        let mut membership = vec![None; requests.len()];
        // Group starts are visited in painter order. Once we find the last
        // write that a reader depends on, every later candidate can reuse it.
        let mut earliest_capture = vec![None; requests.len()];
        let mut writes = Vec::new();
        for (start, a) in requests.iter().enumerate() {
            if membership[start].is_some() {
                continue;
            }
            writes.clear();
            let mut group = vec![*a];
            let mut indices = [start; 16];
            let mut levels = a.levels;
            let mut gaussian_bytes = a.gaussian.map_or(0, |request| request.bytes());
            for (index, (b, earliest)) in requests
                .iter()
                .zip(&mut earliest_capture)
                .enumerate()
                .skip(start + 1)
            {
                if b.instance - a.instance > 512 || group.len() == 16 {
                    break;
                }
                if membership[index].is_some()
                    || a.gaussian.is_some() != b.gaussian.is_some()
                    || (a.gaussian.is_none() && a.region[2..] != b.region[2..])
                {
                    continue;
                }
                let earliest = *earliest.get_or_insert_with(|| {
                    let [x, y, width, height] = b.region;
                    let input = Rect::new(
                        f64::from(x),
                        f64::from(y),
                        f64::from(x + width),
                        f64::from(y + height),
                    );
                    // Cache bounds only within this capture's lookahead. Readers
                    // sharing a candidate need many of the same writes.
                    let count = b.instance - a.instance;
                    writes.resize(count, None);
                    (0..count)
                        .rev()
                        .find(|&offset| {
                            writes[offset]
                                .get_or_insert_with(|| write_bounds(a.instance + offset))
                                .is_some_and(|r| {
                                    r.x0 < input.x1
                                        && r.x1 > input.x0
                                        && r.y0 < input.y1
                                        && r.y1 > input.y0
                                })
                        })
                        .map_or(a.instance, |last| a.instance + last + 1)
                });
                if a.instance < earliest {
                    continue;
                }
                let next = levels.max(b.levels);
                let next_gaussian =
                    gaussian_bytes + b.gaussian.map_or(0, |request| request.bytes());
                let bytes = if a.gaussian.is_some() {
                    next_gaussian
                } else {
                    super::backdrop_prefilter::bytes(a.region[2], a.region[3], next)
                        * (group.len() + 1) as u64
                };
                if bytes > 32 * 1024 * 1024 {
                    continue;
                }
                indices[group.len()] = index;
                group.push(*b);
                levels = next;
                gaussian_bytes = next_gaussian;
            }
            if group.len() > 1 {
                let index = result.groups.len();
                for (slot, &reader) in indices[..group.len()].iter().enumerate() {
                    membership[reader] = Some((index, slot));
                }
                result.groups.push(group);
            }
        }
        result.members = requests
            .iter()
            .zip(membership)
            .filter_map(|(request, member)| Some((request.instance, member?)))
            .collect();
        result
    }
}

pub(crate) struct Prefilter {
    pipeline: wgpu::ComputePipeline,
}
impl Prefilter {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("batched backdrop prefilter"),
            source: wgpu::ShaderSource::Wgsl(include_str!("backdrop_batch.wgsl").into()),
        });
        Self {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Plico batched backdrop prefilter"),
                layout: None,
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            }),
        }
    }
    fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) {
        let layout = self.pipeline.get_bind_group_layout(0);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("batched backdrop mip"),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        for level in 1..texture.mip_level_count() {
            let view = |mip| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            };
            let input = view(level - 1);
            let output = view(level);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("batched backdrop mip"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&input),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&output),
                    },
                ],
            });
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(
                (texture.width() >> level).max(1).div_ceil(8),
                (texture.height() >> level).max(1).div_ceil(8),
                texture.depth_or_array_layers(),
            );
        }
    }
}
pub(crate) fn capture(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
    requests: &[Request],
    prefilter: &mut Option<Prefilter>,
    textures: &mut crate::backdrop_pool::Pool,
) -> Vec<wgpu::TextureView> {
    let [_, _, width, height] = requests[0].region;
    let levels = requests.iter().map(|r| r.levels).max().unwrap();
    let texture = textures.acquire(
        device,
        [width, height],
        requests.len() as u32,
        levels,
        crate::backdrop_pool::Kind::Array,
    );
    for (slot, r) in requests.iter().enumerate() {
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: source,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: r.region[0],
                    y: r.region[1],
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: slot as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    if levels > 1 {
        prefilter
            .get_or_insert_with(|| Prefilter::new(device))
            .encode(device, encoder, &texture);
    }
    requests
        .iter()
        .enumerate()
        .map(|(slot, r)| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: slot as u32,
                array_layer_count: Some(1),
                mip_level_count: Some(r.levels),
                ..Default::default()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stages_ignore_unrelated_writes_but_split_dependent_or_different_size_inputs() {
        let requests = [
            Request {
                instance: 0,
                region: [0, 0, 16, 16],
                levels: 3,
                gaussian: None,
            },
            Request {
                instance: 2,
                region: [24, 0, 16, 16],
                levels: 3,
                gaussian: None,
            },
            Request {
                instance: 4,
                region: [48, 0, 16, 16],
                levels: 3,
                gaussian: None,
            },
        ];
        let writes = [
            Some(Rect::new(0., 0., 16., 16.)),
            Some(Rect::new(24., 0., 40., 16.)),
            Some(Rect::new(24., 0., 40., 16.)),
            None,
            Some(Rect::new(48., 0., 64., 16.)),
        ];
        let plan = Plan::new(&requests, |index| writes[index]);
        assert_eq!(plan.groups.len(), 1);
        assert_eq!(plan.groups[0].len(), 2);
        assert!(plan.member(0).is_some() && plan.member(4).is_some());
        assert!(plan.member(2).is_none());
        let mut different = requests;
        different[2].region[2] = 17;
        assert!(
            Plan::new(&different, |index| writes[index])
                .groups
                .is_empty()
        );

        // A write blocks the first capture but precedes both later readers.
        let mut writes = writes;
        writes[1] = Some(Rect::new(24., 0., 64., 16.));
        let plan = Plan::new(&requests, |index| writes[index]);
        assert_eq!(plan.member(0), None);
        assert_eq!(plan.member(2), Some((0, 0)));
        assert_eq!(plan.member(4), Some((0, 1)));
    }
    #[test]
    fn batches_have_bounded_layers_and_payload() {
        let requests: Vec<_> = (0..40)
            .map(|i| Request {
                instance: i,
                region: [i as u32 * 20, 0, 16, 16],
                levels: 3,
                gaussian: None,
            })
            .collect();
        let writes: Vec<_> = requests
            .iter()
            .map(|r| {
                Some(Rect::new(
                    f64::from(r.region[0]),
                    0.,
                    f64::from(r.region[0] + 16),
                    16.,
                ))
            })
            .collect();
        let inspected = std::cell::Cell::new(0);
        let plan = Plan::new(&requests, |index| {
            inspected.set(inspected.get() + 1);
            writes[index]
        });
        assert_eq!(
            plan.groups.iter().map(Vec::len).collect::<Vec<_>>(),
            [16, 16, 8]
        );
        assert_eq!(inspected.get(), 37);
        let huge = [
            Request {
                instance: 0,
                region: [0, 0, 4096, 4096],
                levels: 3,
                gaussian: None,
            },
            Request {
                instance: 1,
                region: [5000, 0, 4096, 4096],
                levels: 3,
                gaussian: None,
            },
        ];
        assert!(Plan::new(&huge, |_| None).groups.is_empty());
    }

    #[test]
    fn samples_writes_only_between_compatible_nearby_readers() {
        let request = |instance, region| Request {
            instance,
            region,
            levels: 3,
            gaussian: None,
        };
        let first = request(4096, [0, 0, 16, 16]);
        let second = request(4100, [32, 0, 16, 16]);
        let incompatible = request(4101, [64, 0, 20, 20]);
        let distant = request(8192, [96, 0, 16, 16]);
        let inspected = std::cell::Cell::new(0);
        let plan = Plan::new(&[first, second, incompatible, distant], |index| {
            assert!((4096..4100).contains(&index));
            inspected.set(inspected.get() + 1);
            None
        });
        assert_eq!(inspected.get(), 4);
        assert_eq!(plan.member(first.instance), Some((0, 0)));
        assert_eq!(plan.member(second.instance), Some((0, 1)));
        assert_eq!(plan.member(incompatible.instance), None);
        assert_eq!(plan.member(distant.instance), None);
    }
}
