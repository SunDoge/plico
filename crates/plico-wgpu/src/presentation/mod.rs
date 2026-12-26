//! Window presentation decisions. A backend opts into a target contract;
//! an ordinary drawable never inherits the previous drawable's contents.
use crate::{Renderer, Result, scene::SceneFramePlan};

#[cfg(any(
    target_os = "windows",
    all(target_os = "linux", feature = "vulkan-presentation")
))]
mod preserved;
#[cfg(any(
    target_os = "windows",
    all(target_os = "linux", feature = "vulkan-presentation")
))]
pub(super) use preserved::{Images, SwapImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strategy {
    Offscreen,
    Full,
    RestoreStrips,
    Preserved,
}

#[derive(Clone, Copy)]
pub(super) enum Target {
    Offscreen,
    // A fresh drawable can restore static strips in the draw pass.
    Fresh,
    // Some backends prefer a full draw to restoring strips.
    FullOnly,
    // Only for explicitly retained images with a stable slot identity.
    #[cfg(any(
        test,
        target_os = "windows",
        all(target_os = "linux", feature = "vulkan-presentation")
    ))]
    Preserved,
}

impl Target {
    pub(super) fn managed(backend: wgpu::Backend, config: &wgpu::SurfaceConfiguration) -> Self {
        use wgpu::{Backend, TextureFormat};
        match (backend, config.format) {
            (_, TextureFormat::Rgba8Unorm)
                if config.usage.contains(wgpu::TextureUsages::COPY_DST) =>
            {
                Self::Fresh
            }
            (Backend::Metal, TextureFormat::Bgra8Unorm) if cfg!(target_os = "macos") => Self::Fresh,
            (Backend::Vulkan, TextureFormat::Bgra8Unorm) if cfg!(target_os = "linux") => {
                Self::FullOnly
            }
            _ => Self::Offscreen,
        }
    }

    pub(super) fn choose(
        self,
        format: wgpu::TextureFormat,
        default_material: bool,
        plan: &SceneFramePlan,
        previous: Option<&SceneFramePlan>,
    ) -> Strategy {
        if matches!(self, Self::Offscreen) {
            return Strategy::Offscreen;
        }
        match format {
            wgpu::TextureFormat::Rgba8Unorm => (),
            wgpu::TextureFormat::Bgra8Unorm if default_material && plan.supports_bgra() => (),
            _ => return Strategy::Offscreen,
        }
        match self {
            Self::Fresh if plan.can_draw_direct(previous) => {
                if plan.regions.is_some() {
                    Strategy::RestoreStrips
                } else {
                    Strategy::Full
                }
            }
            Self::FullOnly if plan.prefers_full_draw() => Strategy::Full,
            #[cfg(any(
                test,
                target_os = "windows",
                all(target_os = "linux", feature = "vulkan-presentation")
            ))]
            Self::Preserved if plan.supports_preserved_target() => Strategy::Preserved,
            _ => Strategy::Offscreen,
        }
    }
}

impl Strategy {
    pub(super) fn encode(
        self,
        renderer: &mut Renderer,
        plan: &SceneFramePlan,
        view: &wgpu::TextureView,
    ) -> Result<wgpu::CommandEncoder> {
        debug_assert_ne!(self, Self::Offscreen);
        renderer.encode_scene_target(
            plan,
            Some(crate::renderer::Drawable {
                view,
                updates: None,
                preserved: self == Self::Preserved,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm, Rgba16Float};

    #[plico_test::gpu]
    fn presentation_contracts(mut renderer: Renderer) {
        let prepared = renderer
            .prepare_scene_frame(&plico_renderer::Scene::new(), [200, 100], [0.; 4])
            .unwrap();
        let full = renderer.plan_prepared_frame(prepared, true);
        let mut viewport = full.clone();
        viewport.regions = Some(vec![[20, 10, 160, 80]]);
        let mut small = full.clone();
        small.regions = Some(vec![[1, 2, 4, 8]]);
        for format in [Rgba8Unorm, Bgra8Unorm] {
            for (target, plan, previous, expected) in [
                (Target::Offscreen, &full, None, Strategy::Offscreen),
                (Target::Fresh, &full, None, Strategy::Full),
                (
                    Target::Fresh,
                    &viewport,
                    Some(&viewport),
                    Strategy::RestoreStrips,
                ),
                (Target::Fresh, &viewport, Some(&full), Strategy::Offscreen),
                (Target::Fresh, &small, None, Strategy::Offscreen),
                (Target::FullOnly, &viewport, None, Strategy::Full),
                (Target::Preserved, &small, None, Strategy::Preserved),
            ] {
                assert_eq!(target.choose(format, true, plan, previous), expected);
                assert_eq!(
                    target.choose(Rgba16Float, true, plan, previous),
                    Strategy::Offscreen
                );
                assert_eq!(
                    target.choose(Bgra8Unorm, false, plan, previous),
                    Strategy::Offscreen
                );
            }
        }
    }
}
