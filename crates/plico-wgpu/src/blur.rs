//! Separable premultiplied Gaussian image filtering, entirely on the GPU.
/// The compute pipeline, or the render-pass pipeline on backends without
/// compute support (WebGL2): the same convolution drawn by a fullscreen
/// triangle into a render attachment.
enum Pass {
    Compute(wgpu::ComputePipeline),
    Render(wgpu::RenderPipeline),
}
pub(crate) struct Blur {
    pass: Pass,
    #[cfg(test)]
    tiled: bool,
}
pub(crate) struct Workspace {
    temporary: wgpu::Texture,
    pub output: wgpu::Texture,
    uniforms: [wgpu::Buffer; 2],
    parameters: Option<[u32; 7]>,
    binds: [wgpu::BindGroup; 2],
    /// Destination views per axis; render passes need them as attachments,
    /// compute passes already address them through the bind group.
    destinations: [wgpu::TextureView; 2],
    pub timing: Option<Timing>,
}
pub(crate) struct ComputeJob {
    binds: [wgpu::BindGroup; 2],
    columns: u32,
    rows: [u32; 2],
    timestamp: Option<(wgpu::QuerySet, u32)>,
}
pub(crate) struct Timing {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    pub readback: wgpu::Buffer,
}
impl Workspace {
    pub fn output_view(&self) -> &wgpu::TextureView {
        &self.destinations[1]
    }

    fn update_parameters(
        &mut self,
        queue: &wgpu::Queue,
        sigma: f32,
        edge: plico_renderer::filter::BlurEdge,
        radius: u32,
        source_ink: Option<[u32; 4]>,
    ) {
        let [left, top, right, bottom] = source_ink.unwrap_or([0; 4]);
        let parameters = [
            sigma.to_bits(),
            edge as u32,
            radius,
            left,
            top,
            right,
            bottom,
        ];
        if self.parameters != Some(parameters) {
            let weight = source_ink.map_or(0., |_| {
                let radius = (4. * sigma).ceil() as i32;
                let falloff = -0.5 / (sigma * sigma);
                (-radius..=radius)
                    .map(|tap| (falloff * (tap * tap) as f32).exp())
                    .sum::<f32>()
            });
            let [sigma, edge, radius, ..] = parameters;
            for (axis, buffer) in self.uniforms.iter().enumerate() {
                queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(&[
                        sigma,
                        axis as u32,
                        edge,
                        radius,
                        left,
                        top,
                        right,
                        bottom,
                        weight.to_bits(),
                        0,
                        0,
                        0,
                    ]),
                );
            }
            self.parameters = Some(parameters);
        }
    }

    pub fn bytes(&self) -> u64 {
        let size = self.output.size();
        u64::from(size.width) * u64::from(size.height) * 4 * 2
    }
}
impl Blur {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_source(device, include_str!("blur.wgsl"), false, &[])
    }
    pub fn for_backdrop(device: &wgpu::Device) -> Self {
        Self::with_source(
            device,
            include_str!("blur.wgsl"),
            false,
            &[("FIXED_CLAMP", 1.)],
        )
    }
    #[cfg(test)]
    pub fn tiled(device: &wgpu::Device) -> Self {
        Self::with_source(
            device,
            include_str!("../tests/assets/blur-tiled.wgsl"),
            true,
            &[],
        )
    }
    fn with_source(
        device: &wgpu::Device,
        source: &str,
        _tiled: bool,
        constants: &[(&str, f64)],
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Plico Gaussian blur"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pass = if crate::mipmap::MipGenerator::supported(device) {
            Pass::Compute(
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("Plico separable blur"),
                    layout: None,
                    module: &module,
                    entry_point: Some("main"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    cache: None,
                }),
            )
        } else {
            let render = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Plico Gaussian blur pass"),
                source: wgpu::ShaderSource::Wgsl(include_str!("blur_pass.wgsl").into()),
            });
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Plico blur pass layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(16),
                        },
                        count: None,
                    },
                ],
            });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Plico blur pass pipeline"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            Pass::Render(
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Plico Gaussian blur pass"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &render,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &render,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                }),
            )
        };
        Self {
            #[cfg(test)]
            tiled: _tiled,
            pass,
        }
    }
    pub fn workspace(
        &self,
        device: &wgpu::Device,
        source: &wgpu::Texture,
        size: [u32; 2],
    ) -> Workspace {
        self.workspace_with_output(device, source, size, None)
    }

    pub fn foreground_workspace(
        &self,
        device: &wgpu::Device,
        source: &wgpu::Texture,
        size: [u32; 2],
    ) -> Workspace {
        // The layer's unfiltered raster has no readers after the first axis.
        // Keep one temporary per layer, then write the second axis back.
        self.workspace_with_output(device, source, size, Some(source))
    }

    fn workspace_with_output(
        &self,
        device: &wgpu::Device,
        source: &wgpu::Texture,
        size: [u32; 2],
        output: Option<&wgpu::Texture>,
    ) -> Workspace {
        let storage = matches!(self.pass, Pass::Compute(_));
        let usage = wgpu::TextureUsages::TEXTURE_BINDING
            | if storage {
                wgpu::TextureUsages::STORAGE_BINDING
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            };
        let allocate = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Plico pooled blur intermediate"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage,
                view_formats: &[],
            })
        };
        let temporary = allocate();
        let output = output.cloned().unwrap_or_else(allocate);
        let uniforms = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Plico pooled blur parameters"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let destinations = [
            temporary.create_view(&Default::default()),
            output.create_view(&Default::default()),
        ];
        let source_view = source.create_view(&Default::default());
        let binds = std::array::from_fn(|axis| {
            let input = if axis == 0 {
                &source_view
            } else {
                &destinations[0]
            };
            let destination = &destinations[axis];
            match &self.pass {
                Pass::Compute(pipeline) => device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Plico pooled blur axis"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(input),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(destination),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniforms[axis].as_entire_binding(),
                        },
                    ],
                }),
                Pass::Render(pipeline) => device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Plico pooled blur axis"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(input),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: uniforms[axis].as_entire_binding(),
                        },
                    ],
                }),
            }
        });
        // Only the isolated-filter unit profiler reads these query buffers.
        // The app frame timer already brackets both passes with its frame
        // query; resolving four extra timestamps per blur would skew it.
        let timing = (cfg!(test) && device.features().contains(wgpu::Features::TIMESTAMP_QUERY))
            .then(|| Timing {
                queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("Plico blur timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 4,
                }),
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 32,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 32,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            });
        Workspace {
            temporary,
            output,
            uniforms,
            parameters: None,
            binds,
            destinations,
            timing,
        }
    }
    pub fn dispatch_backdrop_axes(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::ComputePass<'_>,
        workspace: &mut Workspace,
        sigma: f32,
        radius: u32,
    ) {
        let Pass::Compute(pipeline) = &self.pass else {
            unreachable!("fixed backdrops require compute");
        };
        workspace.update_parameters(
            queue,
            sigma,
            plico_renderer::filter::BlurEdge::Clamp,
            radius,
            None,
        );
        Self::dispatch_axes(pipeline, pass, workspace, workspace.temporary.height());
    }

    fn dispatch_axes(
        pipeline: &wgpu::ComputePipeline,
        pass: &mut wgpu::ComputePass<'_>,
        workspace: &Workspace,
        horizontal_rows: u32,
    ) {
        let size = workspace.temporary.size();
        pass.set_pipeline(pipeline);
        for (bind, rows) in workspace.binds.iter().zip([horizontal_rows, size.height]) {
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups(size.width.div_ceil(8), rows.div_ceil(8), 1);
        }
    }

    pub fn supports_pass_timing(&self) -> bool {
        #[cfg(test)]
        if self.tiled {
            return false;
        }
        matches!(&self.pass, Pass::Compute(_))
    }

    fn prepare_axes(
        &self,
        queue: &wgpu::Queue,
        workspace: &mut Workspace,
        filter: plico_renderer::filter::GaussianBlur,
        source_ink: Option<[u32; 4]>,
    ) -> (u32, u64) {
        let size = workspace.temporary.size();
        let source_ink = source_ink.filter(|&[left, top, right, bottom]| {
            self.supports_pass_timing()
                && filter.edge == plico_renderer::filter::BlurEdge::Transparent
                && left < right
                && right <= size.width
                && top < bottom
                && bottom <= size.height
                && bottom - top < size.height
        });
        let horizontal_rows = source_ink.map_or(size.height, |[_, top, _, bottom]| bottom - top);
        let pixels = u64::from(size.width) * (u64::from(horizontal_rows) + u64::from(size.height));
        workspace.update_parameters(queue, filter.sigma, filter.edge, 0, source_ink);
        (horizontal_rows, pixels)
    }

    pub fn queue_compute_job(
        &self,
        queue: &wgpu::Queue,
        workspace: &mut Workspace,
        filter: plico_renderer::filter::GaussianBlur,
        source_ink: Option<[u32; 4]>,
        jobs: &mut Vec<ComputeJob>,
        timestamp: Option<(wgpu::QuerySet, u32)>,
    ) -> u64 {
        let (horizontal_rows, pixels) = self.prepare_axes(queue, workspace, filter, source_ink);
        let size = workspace.temporary.size();
        jobs.push(ComputeJob {
            binds: workspace.binds.clone(),
            columns: size.width.div_ceil(8),
            rows: [horizontal_rows.div_ceil(8), size.height.div_ceil(8)],
            timestamp,
        });
        pixels
    }

    pub fn encode_many(&self, encoder: &mut wgpu::CommandEncoder, jobs: &[ComputeJob]) {
        let Pass::Compute(pipeline) = &self.pass else {
            unreachable!("queued foreground convolution requires compute");
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Plico batched foreground Gaussian"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        for job in jobs {
            if let Some((set, start)) = &job.timestamp {
                pass.write_timestamp(set, *start);
            }
            for (bind, rows) in job.binds.iter().zip(job.rows) {
                pass.set_bind_group(0, bind, &[]);
                pass.dispatch_workgroups(job.columns, rows, 1);
            }
            if let Some((set, start)) = &job.timestamp {
                pass.write_timestamp(set, *start + 1);
            }
        }
    }

    pub fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        workspace: &mut Workspace,
        filter: plico_renderer::filter::GaussianBlur,
        source_ink: Option<[u32; 4]>,
        timestamps: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) -> u64 {
        let size = workspace.temporary.size();
        let (horizontal_rows, pixels) = self.prepare_axes(queue, workspace, filter, source_ink);
        // wgpu tracks texture usages for each dispatch, so the vertical
        // axis can sample the horizontal result in the same compute pass.
        if self.supports_pass_timing()
            && (timestamps.is_some() || workspace.timing.is_none())
            && let Pass::Compute(pipeline) = &self.pass
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Plico Gaussian blur"),
                timestamp_writes: timestamps,
            });
            Self::dispatch_axes(pipeline, &mut pass, workspace, horizontal_rows);
            return pixels;
        }
        for axis in 0..2 {
            match &self.pass {
                Pass::Compute(pipeline) => {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("Plico Gaussian axis"),
                        timestamp_writes: workspace.timing.as_ref().map(|t| {
                            wgpu::ComputePassTimestampWrites {
                                query_set: &t.queries,
                                beginning_of_pass_write_index: Some(axis as u32 * 2),
                                end_of_pass_write_index: Some(axis as u32 * 2 + 1),
                            }
                        }),
                    });
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &workspace.binds[axis], &[]);
                    #[cfg(test)]
                    if self.tiled {
                        if axis == 0 {
                            pass.dispatch_workgroups(size.width.div_ceil(32), size.height, 1);
                        } else {
                            pass.dispatch_workgroups(size.width, size.height.div_ceil(32), 1);
                        }
                        continue;
                    }
                    let rows = if axis == 0 {
                        horizontal_rows
                    } else {
                        size.height
                    };
                    pass.dispatch_workgroups(size.width.div_ceil(8), rows.div_ceil(8), 1);
                }
                Pass::Render(pipeline) => {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Plico Gaussian axis"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &workspace.destinations[axis],
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &workspace.binds[axis], &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
        if let Some(timing) = &workspace.timing {
            encoder.resolve_query_set(&timing.queries, 0..4, &timing.resolve, 0);
            encoder.copy_buffer_to_buffer(&timing.resolve, 0, &timing.readback, 0, 32);
        }
        pixels
    }
}
