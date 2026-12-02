//! Retained icon replacement and picture crossfade from MyGO ui/content.go at 2b2ff53d (MIT).
use super::*;
use plico_renderer::style::PictureBlend;

pub(crate) struct Replacement {
    started: Duration,
    blend: Arc<PictureBlend>,
}

impl Replacement {
    pub(super) fn new(old: &Paint, started: Duration) -> Self {
        Self {
            started,
            blend: Arc::new(PictureBlend {
                previous_image: old.image.clone(),
                previous_svg: old.svg.clone(),
                previous_color: old.text_color,
                progress: 0.,
                scale_icons: false,
            }),
        }
    }
}

impl Adapter {
    pub(super) fn present_picture_replacements(&mut self, engine: &Engine) {
        if self.picture_motions.is_empty() {
            return;
        }
        let physics = plico::SpringOptions::CONTENT_REPLACEMENT.physics();
        self.picture_motions.retain(|id, motion| {
            let Some(&index) = self.placed_indices.get(id) else {
                return false;
            };
            let paint = &mut self.placed[index].paint;
            let elapsed = engine.time().now.saturating_sub(motion.started);
            let (remaining, velocity) = physics.sample(1., 0., elapsed.as_secs_f64());
            let active = !physics.at_rest(remaining, velocity);
            paint.set_picture_blend(None);
            if active {
                let blend = Arc::make_mut(&mut motion.blend);
                blend.progress = (1. - remaining).clamp(0., 1.) as f32;
                blend.scale_icons = !engine.display_preferences().reduce_motion;
                paint.set_picture_blend(Some(motion.blend.clone()));
            }
            self.scene_dirty_nodes.insert(*id);
            self.stats.paint_writes += 1;
            active
        });
    }
}
