//! Conservative local ink for retained command buffers. Only replay culls:
//! the complete scene remains available for another viewport or transform.
use super::{Affine, CommandBuffer, PaintCommand as Op, Rect, Scene, Shape};

// Like MyGO's flow spans, but group siblings in painter order so grids,
// overlapping rows and horizontal flows all use the same conservative test.
pub(super) const BLOCK: usize = 32;
#[derive(Clone, Debug)]
pub(super) enum Ink {
    Small(Option<Rect>),
    Indexed {
        bounds: Option<Rect>,
        blocks: Box<[Option<Rect>]>,
    },
}

impl CommandBuffer {
    fn index(&self) -> &Ink {
        self.0.ink.get_or_init(|| {
            if self.len() < BLOCK * 2 {
                return Ink::Small(measure(self, None));
            }
            // Blocks containing an unmatched clip or unknown effect are
            // replayed normally, even if adjacent blocks can be skipped.
            let blocks: Box<[_]> = self.chunks(BLOCK).map(|ops| measure(ops, None)).collect();
            let bounds = blocks
                .iter()
                .copied()
                .reduce(|a, b| Some(a?.union(b?)))
                .flatten();
            Ink::Indexed { bounds, blocks }
        })
    }

    pub(super) fn ink(&self) -> Option<Rect> {
        match self.index() {
            Ink::Small(bounds) | Ink::Indexed { bounds, .. } => *bounds,
        }
    }

    pub(super) fn block_ink(&self, start: usize) -> Option<Rect> {
        match self.index() {
            Ink::Small(_) => None,
            Ink::Indexed { blocks, .. } => blocks[start / BLOCK],
        }
    }
}

fn measure(ops: &[Op], mut last_text: Option<Rect>) -> Option<Rect> {
    let mut union: Option<Rect> = None;
    let mut clips = 0usize;
    for (index, op) in ops.iter().enumerate() {
        let (transform, rect) = match op {
            Op::Fragment { scene, transform } if scene.text_motion == kurbo::Vec2::ZERO => {
                (transform, scene.commands.ink()?)
            }
            Op::Fill {
                shape, transform, ..
            }
            | Op::Erase {
                shape, transform, ..
            } => (transform, shape.bounding_box()),
            Op::Stroke {
                style,
                transform,
                shape,
                ..
            } => {
                let pad = style.width * style.miter_limit.max(2.);
                (transform, shape.bounding_box().inflate(pad, pad))
            }
            Op::BoxShadow {
                rect,
                std_dev,
                transform,
                ..
            } => {
                let pad = 4. * std_dev;
                (transform, rect.inflate(pad, pad))
            }
            Op::InsetBoxShadow {
                bounds, transform, ..
            } => (transform, *bounds),
            Op::Svg {
                document,
                transform,
            } => {
                let size = document.0.size();
                (
                    transform,
                    Rect::new(0., 0., size.width().into(), size.height().into()),
                )
            }
            Op::Paragraph { transform, .. } if index + 1 == ops.len() => {
                (transform, last_text.take()?)
            }
            Op::PushClip { .. } => {
                clips += 1;
                continue;
            }
            Op::PopLayer => {
                clips = clips.checked_sub(1)?;
                continue;
            }
            // Layers can filter or sample other pixels. Unknown commands
            // and unbalanced fragments must remain in the replay stream.
            _ => return None,
        };
        let rect = transform.transform_rect_bbox(rect);
        if !rect.is_finite() {
            return None;
        }
        union = Some(union.map_or(rect, |prev| prev.union(rect)));
    }
    if clips == 0 { union } else { None }
}

impl Scene {
    /// Record a paragraph with the matching shaped layout. The ink hint is
    /// discarded on mutation just like the other retained buffer metadata.
    pub fn draw_measured_paragraph(
        &mut self,
        request: std::sync::Arc<crate::paragraph::ParagraphRequest>,
        layout: &dyn crate::paragraph::NativeParagraph,
        transform: Affine,
    ) {
        self.draw_paragraph(request, transform);
        if self.commands.len() < BLOCK
            && let Some([x0, y0, x1, y1]) = layout.ink_bounds()
        {
            let ink = Rect::new(x0, y0, x1, y1);
            self.commands
                .0
                .ink
                .get_or_init(|| Ink::Small(measure(&self.commands, Some(ink))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::prepared::PreparedCommands;
    use peniko::{Color, Fill};

    fn tile() -> Scene {
        let mut scene = Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::BLACK,
            None,
            &Rect::new(0., 0., 10., 10.),
        );
        scene
    }

    fn visible(content: &Scene, x: f64) -> PreparedCommands {
        let mut root = Scene::new();
        root.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 10., 10.));
        root.append_cached_scene(content.clone(), Affine::translate((-x, 0.)));
        root.pop_layer();
        PreparedCommands::expand_for_replay(&root, None, true)
    }

    #[test]
    fn replay_indexes_unordered_fragments_and_invalidates_on_edit() {
        let mut strip = Scene::new();
        let item = tile();
        for index in (0..257).rev() {
            strip.append_cached_scene(item.clone(), Affine::translate((20. * index as f64, 0.)));
        }
        for x in [0., 2560., 5120., 0.] {
            let replay = visible(&strip, x);
            assert_eq!(replay.len(), 3);
            assert!(
                matches!(replay.get(1), Some(Op::Fill { transform, .. }) if *transform == Affine::IDENTITY)
            );
        }
        let old = strip.clone();
        strip.commands[0] = strip.commands[256].clone();
        assert_eq!(visible(&strip, 0.).len(), 4);
        assert_eq!(visible(&strip, 5120.).len(), 2);
        assert_eq!(visible(&old, 5120.).len(), 3);
        strip.reset();
        strip.append_cached_scene(item, Affine::IDENTITY);
        assert_eq!(visible(&strip, 0.).len(), 3);
    }

    #[test]
    fn unbounded_effects_and_shadow_overhang_survive_clips() {
        let mut shadow = Scene::new();
        shadow.draw_box_shadow(
            Affine::IDENTITY,
            Rect::new(-20., 0., -10., 10.),
            Color::BLACK,
            2.,
            4.,
        );
        assert_eq!(visible(&shadow, 0.).len(), 3);
        assert_eq!(visible(&shadow, 50.).len(), 2);
        let mut layer = Scene::new();
        layer.push_opacity_layer(0.5);
        layer.append_cached_scene(tile(), Affine::IDENTITY);
        layer.pop_layer();
        assert_eq!(visible(&layer, 50.).len(), 5);
    }
}
