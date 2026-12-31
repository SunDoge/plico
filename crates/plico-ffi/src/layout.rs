//! A persistent Taffy tree per layout, synchronized in one call per declaration.
mod style;
#[cfg(test)]
mod tests;

use crate::{
    abi::{Handles, Rect, Size, input, output},
    error::{Error, Result, argument, boundary, host},
};
use std::ffi::c_void;
use style::Node;
use taffy::{AvailableSpace, NodeId, Size as TSize, TaffyTree, compute_leaf_layout};

#[repr(C)]
pub struct Constraints {
    known: Size,
    available: Size,
}

type Measure = unsafe extern "C" fn(*mut c_void, u32, *const Constraints, *mut Size) -> i32;

fn available(space: AvailableSpace) -> f32 {
    match space {
        AvailableSpace::Definite(px) => px,
        AvailableSpace::MinContent => -1.,
        AvailableSpace::MaxContent => -2.,
    }
}

struct Layout {
    tree: TaffyTree<u32>,
    ids: Vec<NodeId>,
    previous: Vec<Node>,
    depths: Vec<u16>,
    rects: Vec<Rect>,
}

impl Layout {
    fn new() -> Self {
        Self {
            tree: TaffyTree::new(),
            ids: Vec::new(),
            previous: Vec::new(),
            depths: Vec::new(),
            rects: Vec::new(),
        }
    }
    fn sync(&mut self, nodes: &[Node], measuring: bool) -> Result<()> {
        let mut rebuild = self.previous.len() != nodes.len();
        self.depths.clear();
        for (i, node) in nodes.iter().enumerate() {
            let invalid = |reason| Error::Invalid {
                kind: "layout node",
                index: i,
                reason,
            };
            if node.parent as usize >= i.max(1) {
                return Err(invalid(
                    "parent must precede child and root must have parent 0",
                ));
            }
            let depth = if i == 0 {
                0
            } else {
                self.depths[node.parent as usize] + 1
            };
            if depth > 64 {
                return Err(invalid("nesting exceeds 64"));
            }
            self.depths.push(depth);
            if !measuring && node.measure_revision != 0 {
                return Err(invalid("missing measure callback"));
            }
            if self.previous.get(i) != Some(node) {
                node.validate(i)?;
                rebuild |= self
                    .previous
                    .get(i)
                    .is_none_or(|old| old.parent != node.parent);
            }
        }

        if rebuild {
            self.previous.clear();
            self.ids.clear();
            self.tree.clear();
            self.tree.disable_rounding();
            for (i, node) in nodes.iter().enumerate() {
                let id = self
                    .tree
                    .new_leaf_with_context(node.style(), i as u32)
                    .map_err(host)?;
                if i != 0 {
                    self.tree
                        .add_child(self.ids[node.parent as usize], id)
                        .map_err(host)?;
                }
                self.ids.push(id);
            }
            self.previous.extend_from_slice(nodes);
        } else {
            for ((node, old), &id) in nodes.iter().zip(&mut self.previous).zip(&self.ids) {
                if old != node {
                    // set_style also invalidates ancestors when only the measure revision changed.
                    self.tree.set_style(id, node.style()).map_err(host)?;
                    *old = *node;
                }
            }
        }
        Ok(())
    }

    fn compute(
        &mut self,
        nodes: &[Node],
        viewport: Size,
        measure: Option<Measure>,
        user: *mut c_void,
    ) -> Result<()> {
        self.sync(nodes, measure.is_some())?;
        let size = TSize {
            width: AvailableSpace::Definite(viewport.width),
            height: AvailableSpace::Definite(viewport.height),
        };
        let mut failed = None;
        self.tree
            .compute_layout_with_measure(self.ids[0], size, |inputs, _, index, style| {
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.,
                    |known, space| {
                        let (Some(callback), Some(&mut i)) = (measure, index) else {
                            return TSize::ZERO;
                        };
                        if nodes[i as usize].measure_revision == 0 || failed.is_some() {
                            return TSize::ZERO;
                        }
                        let constraints = Constraints {
                            known: Size {
                                width: known.width.unwrap_or(-1.),
                                height: known.height.unwrap_or(-1.),
                            },
                            available: Size {
                                width: available(space.width),
                                height: available(space.height),
                            },
                        };
                        let mut measured = Size::default();
                        // The callback and its user pointer are borrowed only for this call.
                        let status = unsafe { callback(user, i, &constraints, &mut measured) };
                        if status != 0
                            || [measured.width, measured.height]
                                .into_iter()
                                .any(|x| !x.is_finite() || x < 0.)
                        {
                            failed = Some(i);
                            return TSize::ZERO;
                        }
                        TSize {
                            width: known.width.unwrap_or(measured.width),
                            height: known.height.unwrap_or(measured.height),
                        }
                    },
                )
            })
            .map_err(host)?;
        if let Some(index) = failed {
            // Do not reuse provisional zero measurements after a callback failure.
            self.previous.clear();
            return Err(Error::Invalid {
                kind: "layout node",
                index: index as usize,
                reason: "measurement failed",
            });
        }
        self.rects.clear();
        for (i, &id) in self.ids.iter().enumerate() {
            let layout = self.tree.layout(id).map_err(host)?;
            let parent = if i == 0 {
                Rect::default()
            } else {
                self.rects[nodes[i].parent as usize]
            };
            let rect = Rect {
                x: parent.x + layout.location.x,
                y: parent.y + layout.location.y,
                width: layout.size.width,
                height: layout.size.height,
            };
            if !rect.valid() {
                return Err(Error::Invalid {
                    kind: "layout node",
                    index: i,
                    reason: "non-finite layout result",
                });
            }
            self.rects.push(rect);
        }
        Ok(())
    }
}

thread_local! {
    static LAYOUTS: Handles<Layout> = Handles::default();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_layout_create_v1(out: *mut u64) -> i32 {
    boundary(|| {
        let out = output(out)?;
        let id = LAYOUTS.with(|layouts| layouts.insert(Layout::new()))?;
        unsafe { out.write(id) };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn plico_layout_destroy_v1(id: u64) -> i32 {
    boundary(|| LAYOUTS.with(|layouts| layouts.remove(id)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_layout_compute_v1(
    id: u64,
    nodes: *const Node,
    count: usize,
    width: f32,
    height: f32,
    measure: Option<Measure>,
    user: *mut c_void,
    out: *mut Rect,
    capacity: usize,
) -> i32 {
    boundary(|| {
        let viewport = Size { width, height };
        if !(1..=1_048_576).contains(&count)
            || [viewport.width, viewport.height]
                .into_iter()
                .any(|x| !x.is_finite() || x < 0.)
        {
            return Err(argument("invalid layout count or viewport"));
        }
        if capacity < count {
            return Err(Error::Capacity { required: count });
        }
        let out = output(out)?;
        let nodes = unsafe { input(nodes, count)? };
        let handle = LAYOUTS.with(|layouts| layouts.get(id))?;
        let mut layout = handle.try_borrow_mut().map_err(|_| Error::Busy)?;
        layout.compute(nodes, viewport, measure, user)?;
        unsafe {
            out.as_ptr()
                .copy_from_nonoverlapping(layout.rects.as_ptr(), count)
        };
        Ok(())
    })
}
