//! Shared by native swapchains. The backend owns acquisition, synchronization,
//! and presentation. Advance history only after successful presentation.
use super::{Strategy, Target};
use crate::{
    Renderer, Result,
    scene::{
        SceneFramePlan,
        image_history::{ImageHistory, RedrawPolicy},
    },
};

pub(in crate::window) struct SwapImage {
    pub(in crate::window) view: Option<wgpu::TextureView>,
    pub(in crate::window) texture: wgpu::Texture,
}
impl SwapImage {
    fn view(&mut self) -> &wgpu::TextureView {
        self.view
            .get_or_insert_with(|| self.texture.create_view(&Default::default()))
    }
}
#[derive(Default)]
pub(in crate::window) struct Images {
    pub(in crate::window) buffers: Vec<SwapImage>,
    pub(in crate::window) history: ImageHistory,
    policy: RedrawPolicy,
    #[cfg(test)]
    pub(in crate::window) capture: Option<(crate::readback::Layout, wgpu::Buffer)>,
}
impl Images {
    pub(in crate::window) fn new(buffers: Vec<SwapImage>) -> Self {
        Self {
            buffers,
            ..Self::default()
        }
    }
    // Report actual writes synchronously. DXGI needs the repaired scissors,
    // while Vulkan can present hints from the logical scene damage instead.
    pub(in crate::window) fn encode(
        &mut self,
        renderer: &mut Renderer,
        slot: usize,
        plan: &mut SceneFramePlan,
        previous_direct: bool,
        primed: Option<wgpu::CommandEncoder>,
        writes: &mut dyn FnMut(&[[u32; 4]]),
    ) -> Result<(wgpu::CommandEncoder, bool)> {
        let image = &mut self.buffers[slot];
        let direct = primed.is_none()
            && Target::Preserved.choose(
                image.texture.format(),
                renderer.default_material_active(),
                plan,
                None,
            ) == Strategy::Preserved;
        let mut encoder = if direct {
            let mut repaired = self.history.repair(slot, plan);
            self.policy.choose(&mut repaired);
            writes(repaired.regions.as_deref().unwrap_or_default());
            Strategy::Preserved.encode(renderer, &repaired, image.view())?
        } else {
            // The offscreen target can be stale across many image rotations.
            writes(&[]);
            let mut encoder = if let Some(encoder) = primed {
                encoder
            } else {
                if previous_direct {
                    plan.require_full_redraw();
                }
                renderer.encode_scene_target(plan, None)?
            };
            if image.texture.format() == wgpu::TextureFormat::Rgba8Unorm
                && image
                    .texture
                    .usage()
                    .contains(wgpu::TextureUsages::COPY_DST)
            {
                renderer.encode_present_copy(&mut encoder, &image.texture);
            } else {
                renderer.encode_present_blit(&mut encoder, image.view());
            }
            encoder
        };
        #[cfg(test)]
        if let Some((layout, buffer)) = &self.capture {
            layout.copy(&mut encoder, &image.texture, buffer);
        }
        encoder.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::TextureTransition {
                texture: &image.texture,
                selector: None,
                state: wgpu::TextureUses::PRESENT,
            }),
        );
        Ok((encoder, direct))
    }
}

impl crate::window::WgpuWindow {
    pub(in crate::window) fn prime_preserved(
        &mut self,
        plan: &SceneFramePlan,
        initial: bool,
    ) -> Result<Option<wgpu::CommandEncoder>> {
        if !initial {
            return Ok(None);
        }
        let encoder = self.renderer.prime_scene_plan(plan.clone())?;
        self.initial_frame_ready = true;
        self.window.show();
        Ok(Some(encoder))
    }

    pub(in crate::window) fn finish_preserved(
        &mut self,
        slot: usize,
        mut plan: SceneFramePlan,
        direct: bool,
    ) {
        self.swap
            .as_mut()
            .unwrap()
            .images
            .history
            .presented(slot, &mut plan);
        self.retained_size = Some([self.config.width, self.config.height]);
        self.direct_frame = direct.then_some(plan);
    }
}
