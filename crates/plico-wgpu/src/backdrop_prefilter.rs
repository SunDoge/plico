//! Transient backdrop area pyramid. Render passes also work without compute.

use crate::bindings;
pub(crate) enum Prefilter {
    Compute(crate::mipmap::MipGenerator),
    Render {
        pipeline: wgpu::RenderPipeline,
        layout: wgpu::BindGroupLayout,
    },
}
impl Prefilter {
    pub fn new(device: &wgpu::Device) -> Self {
        if crate::mipmap::MipGenerator::supported(device) {
            return Self::Compute(crate::mipmap::MipGenerator::new(device));
        }
        let layout = bindings::layout(
            device,
            Some("Plico backdrop prefilter"),
            [(
                wgpu::ShaderStages::FRAGMENT,
                bindings::sampled(wgpu::TextureViewDimension::D2, false),
            )],
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop area prefilter"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("fullscreen_vertex.wgsl"),
                    include_str!("backdrop_prefilter.wgsl"),
                    include_str!("prefilter_area.wgsl")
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
            "Plico backdrop area prefilter",
            &pipeline_layout,
            &shader,
            (wgpu::TextureFormat::Rgba8Unorm, None),
            ("vs", "fs"),
            &[],
        );
        Self::Render { pipeline, layout }
    }
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) {
        let (pipeline, layout) = match self {
            Self::Compute(generator) => {
                generator.encode(device, encoder, texture);
                return;
            }
            Self::Render { pipeline, layout } => (pipeline, layout),
        };
        let view = |level| crate::mipmap::mip_view(texture, level, None);
        for level in 1..texture.mip_level_count() {
            let source = view(level - 1);
            let destination = view(level);
            let bind = bindings::group(
                device,
                Some("Plico backdrop prefilter step"),
                layout,
                [wgpu::BindingResource::TextureView(&source)],
            );
            let mut pass = crate::pass::color(
                encoder,
                Some("Plico backdrop prefilter step"),
                &destination,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            );
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
pub(crate) fn levels(width: u32, height: u32, max_sigma: Option<f32>) -> u32 {
    max_sigma.map_or(1, |sigma| {
        let requested = sigma.max(1.).log2().ceil() as u32;
        requested.min(width.max(height).ilog2()) + 1
    })
}
pub(crate) fn bytes(width: u32, height: u32, levels: u32) -> u64 {
    (0..levels)
        .map(|level| u64::from((width >> level).max(1)) * u64::from((height >> level).max(1)) * 4)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_count_follows_sigma_and_payload_is_bounded_for_odd_and_thin_regions() {
        assert_eq!(levels(2048, 1024, None), 1);
        assert_eq!(levels(2048, 1024, Some(0.)), 1);
        assert_eq!(levels(2048, 1024, Some(1.)), 1);
        assert_eq!(levels(2048, 1024, Some(8.)), 4);
        assert_eq!(levels(2048, 1024, Some(12.)), 5);
        assert_eq!(levels(1, 1, Some(128.)), 1);
        for width in [1, 3, 127, 2048] {
            for height in [1, 3, 95, 1024] {
                let count = levels(width, height, Some(128.));
                assert!(bytes(width, height, count) <= u64::from(width) * u64::from(height) * 8);
            }
        }
    }
}
