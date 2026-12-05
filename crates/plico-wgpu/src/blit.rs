use crate::bindings;
pub(crate) struct Blitter {
    pub format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    source: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}
impl Blitter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = bindings::layout(
            device,
            Some("Plico frame copy"),
            [(
                wgpu::ShaderStages::FRAGMENT,
                bindings::sampled(wgpu::TextureViewDimension::D2, false),
            )],
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pixel-exact frame copy"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "const TARGET_SRGB:bool={};\n{}",
                    format.remove_srgb_suffix() != format,
                    include_str!("blit.wgsl")
                )
                .into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::pipeline::fullscreen_color(
            device,
            "Plico present",
            &pipeline_layout,
            &shader,
            (format, None),
            ("vs", "fs"),
            &[],
        );
        Self {
            format,
            layout,
            pipeline,
            source: None,
        }
    }
    pub fn clear_source(&mut self) {
        self.source = None;
    }
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        destination: &wgpu::TextureView,
    ) {
        if self.source.as_ref().is_none_or(|(view, _)| view != source) {
            let bind = bindings::group(
                device,
                None,
                &self.layout,
                [wgpu::BindingResource::TextureView(source)],
            );
            // One source only: replacing a target releases the old view/binding.
            self.source = Some((source.clone(), bind));
        }
        let mut pass = crate::pass::color(
            encoder,
            Some("Plico window composite"),
            destination,
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
        );
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.source.as_ref().unwrap().1, &[]);
        pass.draw(0..3, 0..1);
    }
}
