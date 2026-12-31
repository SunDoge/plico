use super::{Device, FORMAT, Object, create, with_device};
use crate::{
    abi::{input, next_id, utf8},
    error::{Error, Result, argument, boundary, host},
};

fn render(device: &wgpu::Device, module: &wgpu::ShaderModule, blend: bool) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Plico C draw"),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: blend.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_pipeline_create_v1(
    gpu: u64,
    kind: u32,
    source: *const u8,
    len: usize,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        if len == 0 || len > 1 << 20 || kind > 2 {
            return Err(argument("invalid pipeline kind or source length"));
        }
        let source = unsafe { utf8(source, len)? };
        unsafe {
            create(gpu, out, |ctx| {
                let device = &ctx.gpu.device;
                // Stop after the first diagnostic, before using an invalid shader handle.
                let module = ctx.checked(|device| {
                    Ok(device.create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("Plico C WGSL"),
                        source: wgpu::ShaderSource::Wgsl(source.into()),
                    }))
                })?;
                Ok(if kind == 2 {
                    Object::Compute(device.create_compute_pipeline(
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("Plico C compute"),
                            layout: None,
                            module: &module,
                            entry_point: Some("cs_main"),
                            compilation_options: Default::default(),
                            cache: None,
                        },
                    ))
                } else {
                    Object::Render(render(device, &module, kind == 1))
                })
            })
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_bindings_create_v1(
    gpu: u64,
    pipeline: u64,
    resources: *const u64,
    count: usize,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        if !(1..=64).contains(&count) {
            return Err(argument("expected 1 to 64 bindings"));
        }
        let ids = unsafe { input(resources, count)? };
        unsafe {
            create(gpu, out, |ctx| {
                let layout = match ctx.get(pipeline)? {
                    Object::Render(p) => p.get_bind_group_layout(0),
                    Object::Compute(p) => p.get_bind_group_layout(0),
                    _ => return Err(argument("expected a pipeline")),
                };
                let mut entries = Vec::with_capacity(count);
                let mut textures = Vec::new();
                for (index, &id) in ids.iter().enumerate() {
                    let resource = if id == 0 {
                        wgpu::BindingResource::Sampler(&ctx.sampler)
                    } else {
                        match ctx.get(id)? {
                            Object::Buffer(buffer) => buffer.as_entire_binding(),
                            Object::Texture(texture) => {
                                textures.push(id);
                                wgpu::BindingResource::TextureView(&texture.view)
                            }
                            _ => return Err(argument("expected a buffer, texture or sampler")),
                        }
                    };
                    entries.push(wgpu::BindGroupEntry {
                        binding: index as u32,
                        resource,
                    });
                }
                let group = ctx
                    .gpu
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Plico C bindings"),
                        layout: &layout,
                        entries: &entries,
                    });
                Ok(Object::Bindings {
                    pipeline,
                    group,
                    textures,
                })
            })
        }
    })
}

#[repr(C)]
pub struct Pass {
    pipeline: u64,
    bindings: u64,
    target: u64,
    x: u32,
    y: u32,
    z: u32,
    load: u32,
}

impl Device {
    fn encode(&self, passes: &[Pass]) -> Result<wgpu::CommandBuffer> {
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        for (index, pass) in passes.iter().enumerate() {
            let invalid = |reason| Error::Invalid {
                kind: "GPU pass",
                index,
                reason,
            };
            let group = if pass.bindings == 0 {
                None
            } else {
                match self.get(pass.bindings)? {
                    Object::Bindings {
                        pipeline, group, ..
                    } if *pipeline == pass.pipeline => Some(group),
                    _ => return Err(invalid("wrong bindings for pipeline")),
                }
            };
            if pass.x == 0 || pass.y == 0 {
                return Err(invalid("empty draw or dispatch"));
            }
            match self.get(pass.pipeline)? {
                Object::Compute(pipeline) => {
                    let limit = self
                        .gpu
                        .device
                        .limits()
                        .max_compute_workgroups_per_dimension;
                    if pass.target != 0
                        || pass.load != 0
                        || pass.z == 0
                        || pass.x.max(pass.y).max(pass.z) > limit
                    {
                        return Err(invalid("invalid compute dispatch"));
                    }
                    let mut compute = encoder.begin_compute_pass(&Default::default());
                    compute.set_pipeline(pipeline);
                    if let Some(group) = group {
                        compute.set_bind_group(0, group, &[]);
                    }
                    compute.dispatch_workgroups(pass.x, pass.y, pass.z);
                }
                Object::Render(pipeline) => {
                    let target = self.texture(pass.target)?;
                    let load = match pass.load {
                        0 => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        1 => wgpu::LoadOp::Load,
                        _ => return Err(invalid("unknown target load operation")),
                    };
                    let mut render =
                        plico_wgpu::pass::color(&mut encoder, None, &target.view, load);
                    render.set_pipeline(pipeline);
                    if let Some(group) = group {
                        render.set_bind_group(0, group, &[]);
                    }
                    render.draw(0..pass.x, 0..pass.y);
                }
                _ => return Err(invalid("expected a pipeline")),
            }
        }
        Ok(encoder.finish())
    }

    fn execute(&self, passes: &[Pass]) -> Result<()> {
        let commands = self.checked(|_| self.encode(passes))?;
        self.checked(|_| {
            self.gpu
                .queue
                .submit([commands])
                .ok_or_else(|| host("GPU submission failed"))
        })?;
        // Publish revisions only after successful submission. Compute shaders
        // may write any bound storage texture, so conservatively mark the set.
        let revision = next_id()?;
        for pass in passes {
            if pass.target != 0 {
                self.texture(pass.target)?.revision.set(revision);
            } else if let Some(Object::Bindings { textures, .. }) = self.objects.get(&pass.bindings)
            {
                for &id in textures {
                    if let Ok(texture) = self.texture(id) {
                        texture.revision.set(revision);
                    }
                }
            }
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_gpu_execute_v1(gpu: u64, passes: *const Pass, count: usize) -> i32 {
    boundary(|| {
        if !(1..=65536).contains(&count) {
            return Err(argument("invalid GPU pass count"));
        }
        let passes = unsafe { input(passes, count)? };
        with_device(gpu, |ctx| ctx.execute(passes))
    })
}
