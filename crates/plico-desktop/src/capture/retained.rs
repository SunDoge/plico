use super::*;
use plico_renderer::PaintCommand;

/// Work performed by calls to `render_retained`. Each draw submits the scene
/// to wgpu and reads back its physical pixels; a reuse performs neither.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureReuseStats {
    pub draws_and_readbacks: u64,
    pub reused_frames: u64,
}

#[derive(PartialEq)]
struct CaptureKey {
    logical: [u32; 2],
    scale: f64,
    background: [f32; 4],
    font_generation: usize,
}

pub(super) struct RetainedCapture {
    scene: Scene,
    key: CaptureKey,
    pixels: CapturedFrame,
}

fn cacheable(scene: &Scene) -> bool {
    if scene.has_nonlocal_effects() {
        return false;
    }
    fn external(scene: &Scene) -> bool {
        scene.commands.iter().any(|command| match command {
            PaintCommand::ExternalSurface { .. } => true,
            PaintCommand::Fragment { scene, .. } => external(scene),
            _ => false,
        })
    }
    !external(scene)
}

impl CaptureSession {
    /// Capture a deterministic frame sequence while retaining at most its last
    /// readback. Each source declaration still runs (including audio and state).
    pub fn render_retained(
        &mut self,
        source: &mut dyn FrameSource,
        options: CaptureOptions,
    ) -> Result<CapturedFrame, CaptureError> {
        let (_, text) = self.context(options)?;
        let scene = build_scene(source, text, options)?.scene;
        let key = CaptureKey {
            logical: [options.width, options.height],
            scale: options.scale,
            background: source.base_color().components,
            font_generation: text.cache_generation(),
        };
        // A previous snapshot is kept only if every command has immutable inputs.
        // Equal commands can thus safely reuse pixels even across different sources.
        if let Some(last) = &self.retained
            && last.key == key
            && (last.scene.shares_commands_with(&scene) || last.scene == scene)
        {
            self.reuse_stats.reused_frames += 1;
            return Ok(last.pixels.clone());
        }
        self.retained = None;
        let (width, height) = dimensions(options.width, options.height, options.scale)?;
        let rgba = self
            .renderer()?
            .render_scene(&scene, [width, height], key.background, false)?;
        self.reuse_stats.draws_and_readbacks += 1;
        let pixels = CapturedFrame {
            width,
            height,
            rgba: rgba.into(),
        };
        if cacheable(&scene) {
            self.retained = Some(RetainedCapture {
                scene,
                key,
                pixels: pixels.clone(),
            });
        }
        Ok(pixels)
    }

    pub fn capture_reuse_stats(&self) -> CaptureReuseStats {
        self.reuse_stats
    }
}

#[cfg(test)]
mod tests;
