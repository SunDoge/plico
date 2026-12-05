use crate::mesh::{Mesh, PlaneVertex};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use plico_wgpu::bindings;
use wgpu::{BindingResource, ShaderStages as Stage, TextureViewDimension as Dim};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    light: [f32; 4],
    sphere: [f32; 4],
}

pub(crate) struct CausticRenderer {
    uniforms: wgpu::Buffer,
    bind_groups: [wgpu::BindGroup; 2],
    pipeline: wgpu::RenderPipeline,
    mesh: Mesh,
}

impl CausticRenderer {
    pub fn new(device: &wgpu::Device, water_views: &[wgpu::TextureView; 2]) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("caustic_scene.wgsl"));
        let uniforms = bindings::uniform(
            device,
            Some("Plico water caustic uniforms"),
            &Uniforms::zeroed(),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Plico water caustic sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = bindings::layout(
            device,
            Some("Plico water caustic layout"),
            [
                (Stage::VERTEX_FRAGMENT, bindings::UNIFORM),
                (Stage::VERTEX, bindings::sampled(Dim::D2, true)),
                (Stage::VERTEX, bindings::FILTERING_SAMPLER),
            ],
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Plico water caustic pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let bind_groups = std::array::from_fn(|index| {
            bindings::group(
                device,
                Some("Plico water caustic bind group"),
                &layout,
                [
                    uniforms.as_entire_binding(),
                    BindingResource::TextureView(&water_views[index]),
                    BindingResource::Sampler(&sampler),
                ],
            )
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Plico water projected caustics"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(PlaneVertex::layout())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            uniforms,
            bind_groups,
            pipeline,
            mesh: Mesh::water(device, 200),
        }
    }

    pub fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        water_index: usize,
        sphere: [f32; 4],
        light: [f32; 3],
    ) {
        let light = Vec3::from_array(light).normalize();
        queue.write_buffer(
            &self.uniforms,
            0,
            bytemuck::bytes_of(&Uniforms {
                light: [light.x, light.y, light.z, 0.0],
                sphere,
            }),
        );
        let mut pass = plico_wgpu::pass::color(
            encoder,
            Some("Plico water caustic projection"),
            target,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
        );
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_groups[water_index], &[]);
        pass.set_vertex_buffer(0, self.mesh.vertices.slice(..));
        pass.set_index_buffer(self.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.mesh.index_count, 0, 0..1);
    }
}
