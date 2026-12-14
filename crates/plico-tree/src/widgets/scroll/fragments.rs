//! Reuse runs of positioned rows without clipping their shadows or overflowing ink.
use std::cell::Cell;

use kurbo::Affine;
use plico_renderer::Scene;

use crate::{DirtyFlags, PaintCx, Presentation};

const BLOCK: usize = 64;

#[derive(Default)]
pub(super) struct RowFragments(Cell<Option<Vec<Option<Scene>>>>);

impl RowFragments {
    pub(super) fn reset(&mut self) {
        self.0.set(None);
    }

    pub(super) fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let id = cx.node_id;
        let count = cx.tree.pod(id).children.len();
        if cx.paint_clipped_flow(scene) {
            self.0.set(None);
            return;
        }
        if count < 4 * BLOCK {
            cx.paint_children(scene);
            return;
        }
        // Scrolling and layout reset the positioned runs. Only build them when
        // the same geometry is actually painted twice.
        let Some(mut blocks) = self.0.take() else {
            self.0.set(Some(Vec::new()));
            cx.paint_children(scene);
            return;
        };
        blocks.resize_with(count.div_ceil(BLOCK), || None);
        for (block, slot) in blocks.iter_mut().enumerate() {
            let start = block * BLOCK;
            let range = start..(start + BLOCK).min(count);
            let mut dirty = slot.is_none();
            let mut stationary = true;
            for &(_, child) in &cx.tree.pod(id).children[range.clone()] {
                let pod = cx.tree.pod(child);
                dirty |= pod.dirty.contains(DirtyFlags::PAINT);
                // Placement changes can leave a child's local scene clean.
                // Never retain a transformed run, even for its return to rest.
                if pod.presentation != Presentation::default()
                    || (!cx.tree.presentation_motions.is_empty()
                        && cx.tree.presentation_motions.contains_key(&child))
                {
                    stationary = false;
                    break;
                }
            }
            if stationary
                && !dirty
                && let Some(part) = slot
            {
                scene.append_cached_scene(part.clone(), Affine::IDENTITY);
                continue;
            }
            let mut part = Scene::new();
            for index in range {
                let child = cx.tree.pod(id).children[index].1;
                cx.paint_child(child, &mut part);
            }
            *slot = stationary.then(|| part.clone());
            scene.append_cached_scene(part, Affine::IDENTITY);
        }
        self.0.set(Some(blocks));
    }
}
