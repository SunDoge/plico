//! One painter-ordered broad phase for opaque coverage and indivisible ink.
//! Keep the scratch storage across frames, never the visibility verdict.
use super::{DamageRects, DamageRegion, PreparedCommands, Rect};
use crate::{PaintCommand, PrimitiveShape};
use peniko::Brush;

const BLOCK: usize = 32;

#[derive(Default)]
pub(super) struct SpatialIndex {
    entries: Vec<Rect>,
    blocks: Vec<Block>,
}

struct Block {
    bounds: Rect,
    covers: u32,
}

impl SpatialIndex {
    fn insert(&mut self, rect: Rect, cover: bool) {
        let slot = self.entries.len() % BLOCK;
        if slot == 0 {
            self.blocks.push(Block {
                bounds: rect,
                covers: 0,
            });
        }
        let block = self.blocks.last_mut().unwrap();
        block.bounds = block.bounds.union(rect);
        block.covers |= u32::from(cover) << slot;
        self.entries.push(rect);
    }

    pub(super) fn build(
        &mut self,
        commands: &PreparedCommands,
        bounds: &[DamageRegion],
        start: usize,
        stable_suffix: usize,
        regions: &mut DamageRects,
    ) {
        self.entries.clear();
        self.blocks.clear();
        if regions.is_full() || regions.rects.is_empty() {
            return;
        }
        let mut depth = 0usize;
        for (offset, command) in commands.iter_from(start).enumerate() {
            let i = start + offset;
            match command {
                PaintCommand::PushLayer { .. } | PaintCommand::PushClip { .. } => depth += 1,
                PaintCommand::PopLayer => depth = depth.saturating_sub(1),
                PaintCommand::Fill {
                    shape,
                    brush: Brush::Solid(color),
                    transform,
                    ..
                } if depth == 0 && i >= stable_suffix && color.components[3] == 1. => {
                    // Only trust analytical, axis-aligned solid interiors. Exclude
                    // the AA fringe and all clip, group opacity and filter scopes.
                    let [sx, b, c, sy, _, _] = transform.as_coeffs();
                    if b != 0. || c != 0. || sx <= 0. || sy <= 0. {
                        continue;
                    }
                    if let Some(PrimitiveShape::Rect(rect)) = shape.primitive() {
                        let r = transform.transform_rect_bbox(rect).inflate(-1., -1.);
                        if r.is_finite() && r.width() > 0. && r.height() > 0. {
                            self.insert(r, true);
                        }
                    }
                }
                PaintCommand::Fragment { scene, .. } if scene.is_local_replay_run() => {}
                PaintCommand::Paragraph { .. }
                | PaintCommand::MovingParagraph { .. }
                | PaintCommand::Fragment { .. }
                | PaintCommand::Stroke { .. }
                | PaintCommand::GlyphRun { .. } => match bounds[i] {
                    DamageRegion::Empty => {}
                    DamageRegion::Rect(rect) => self.insert(rect, false),
                    DamageRegion::Full => {
                        regions.add(DamageRegion::Full);
                        return;
                    }
                },
                _ => {}
            }
        }
        // Never split damage here: doing so could cut an AA command or create
        // new overlaps after the scissor budget merges adjacent regions.
        for (block, entries) in self.blocks.iter().zip(self.entries.chunks(BLOCK)).rev() {
            if block.covers == 0 {
                continue;
            }
            regions.rects.retain(|&r| {
                if block.bounds.intersect(r) != r {
                    return true;
                }
                let mut mask = block.covers;
                while mask != 0 {
                    if entries[mask.trailing_zeros() as usize].intersect(r) == r {
                        return false;
                    }
                    mask &= mask - 1;
                }
                true
            });
            if regions.rects.is_empty() {
                break;
            }
        }
    }

    pub(super) fn expand(&self, regions: &mut DamageRects) {
        let mut index = 0;
        while index < regions.rects.len() {
            let damage = regions.rects[index];
            let mut expanded = false;
            'search: for (block, entries) in self.blocks.iter().zip(self.entries.chunks(BLOCK)) {
                if damage.intersect(block.bounds).area() <= 0.
                    || damage.union(block.bounds) == damage
                {
                    continue;
                }
                for (i, &rect) in entries.iter().enumerate() {
                    if block.covers & (1 << i) == 0
                        && damage.intersect(rect).area() > 0.
                        && damage.union(rect) != damage
                    {
                        regions.add(DamageRegion::Rect(rect));
                        expanded = true;
                        break 'search;
                    }
                }
            }
            if expanded {
                index = 0;
            } else {
                index += 1;
            }
        }
    }
}
