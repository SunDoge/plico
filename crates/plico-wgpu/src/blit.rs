use crate::bindings;
use std::cell::OnceCell;
use wgpu::TextureFormat;

#[derive(Default)]
pub(crate) struct BlitPipelines {
    layout: OnceCell<wgpu::BindGroupLayout>,
    formats: [OnceCell<wgpu::RenderPipeline>; 4],
}

impl BlitPipelines {
    pub fn blitter(&self, device: &wgpu::Device, format: TextureFormat) -> Option<Blitter> {
        let slot = match format {
            TextureFormat::Rgba8Unorm => 0,
            TextureFormat::Rgba8UnormSrgb => 1,
            TextureFormat::Bgra8Unorm => 2,
            TextureFormat::Bgra8UnormSrgb => 3,
            _ => return None,
        };
        let layout = self.layout.get_or_init(|| {
            bindings::layout(
                device,
                Some("Plico frame copy"),
                [(
                    wgpu::ShaderStages::FRAGMENT,
                    bindings::sampled(wgpu::TextureViewDimension::D2, false),
                )],
            )
        });
        let pipeline =
            self.formats[slot].get_or_init(|| Self::compile_pipeline(device, layout, format));
        Some(Blitter {
            format,
            layout: layout.clone(),
            pipeline: pipeline.clone(),
            source: None,
        })
    }

    fn compile_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        format: TextureFormat,
    ) -> wgpu::RenderPipeline {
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
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        crate::pipeline::fullscreen_color(
            device,
            "Plico present",
            &pipeline_layout,
            &shader,
            (format, None),
            ("vs", "fs"),
            &[],
        )
    }
}

pub(crate) struct Blitter {
    pub format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    source: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}
impl Blitter {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore = "manual benchmark requiring a working wgpu adapter"]
    fn profile_present_pipeline_reuse() {
        let renderer = pollster::block_on(crate::Renderer::new()).unwrap();
        let device = renderer.external_gpu_context().device;
        let shared = BlitPipelines::default();
        let formats = [
            TextureFormat::Rgba8Unorm,
            TextureFormat::Rgba8UnormSrgb,
            TextureFormat::Bgra8Unorm,
            TextureFormat::Bgra8UnormSrgb,
        ];
        let cached = formats.map(|format| shared.blitter(&device, format).unwrap());
        assert!(
            shared
                .blitter(&device, TextureFormat::Rgba16Float)
                .is_none()
        );
        let mut timings = [Vec::new(), Vec::new()];
        for round in 0..48 {
            let slot = round % formats.len();
            let format = formats[slot];
            for step in 0..2 {
                let mode = (round / formats.len() + step) % 2;
                let independent = BlitPipelines::default();
                let cache = if mode == 0 { &independent } else { &shared };
                let start = Instant::now();
                let blitter = cache.blitter(&device, format).unwrap();
                timings[mode].push(start.elapsed());
                assert_eq!(blitter.pipeline == cached[slot].pipeline, mode == 1);
                assert!(blitter.source.is_none());
            }
        }
        for samples in &mut timings {
            samples.sort_unstable();
        }
        eprintln!(
            "{} ({:?}), present-pipeline setup p50: independent {:.3?}, shared {:.3?}",
            renderer.adapter_info().name,
            renderer.adapter_info().backend,
            timings[0][24],
            timings[1][24],
        );
    }
}
