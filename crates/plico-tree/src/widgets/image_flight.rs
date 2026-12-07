//! Window-space image geometry following MyGO ui/match.go (e577a4d7, MIT).
//! See licenses/MyGo-MIT.txt.

use std::{cell::RefCell, rc::Rc};

use kurbo::Rect;
use plico::{Animation, SharedElementGeometry, SharedElementMotion, SpringOptions};

use crate::{Edges, NodeId, PaintCx, Ui, visibility};

/// Presentation shared by two authored locations of the same image. Bind it to
/// one image per frame. Animations affect drawing while layout and hit targets
/// continue to use the destination's rectangle.
#[derive(Clone, Default)]
pub struct SharedImage(Rc<RefCell<Flight>>);

impl PartialEq for SharedImage {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Default)]
struct Flight {
    revision: u64,
    geometry: Option<SharedElementGeometry>,
    spring: Option<SpringOptions>,
    motion: SharedElementMotion,
}

impl SharedImage {
    /// Begin at a mounted thumbnail's last presented cover crop.
    pub fn start_from(
        &self,
        ui: &Ui<'_>,
        source: NodeId,
        dimensions: [f32; 2],
        spring: SpringOptions,
    ) {
        let geometry = ui.rect_of(source).and_then(|bounds| {
            if dimensions
                .iter()
                .any(|value| !value.is_finite() || *value <= 0.)
            {
                return None;
            }
            let visible = visibility::clipped_bounds(ui.tree, source, bounds, Edges::all(0.))?;
            let mut geometry = SharedElementGeometry::cover(rect_parts(bounds), dimensions);
            geometry.clip = rect_parts(visible);
            Some(geometry)
        });
        let mut flight = self.0.borrow_mut();
        let revision = flight.revision.wrapping_add(1);
        *flight = Flight {
            revision,
            geometry,
            spring: geometry.map(|_| spring),
            ..Flight::default()
        };
    }

    /// Animate the next destination from the current frame. Calling this
    /// during a flight carries the existing spring velocity into the new target.
    pub fn retarget(&self, spring: SpringOptions) {
        let mut flight = self.0.borrow_mut();
        flight.spring = Some(spring);
        flight.revision = flight.revision.wrapping_add(1);
    }

    pub(super) fn revision(&self) -> u64 {
        self.0.borrow().revision
    }

    pub(super) fn sample(
        &self,
        cx: &mut PaintCx<'_>,
        art: [f32; 2],
        cover: bool,
    ) -> Option<(Rect, Rect)> {
        let bounds = cx.tree.rect_of(cx.node_id)?;
        let visible = visibility::clipped_bounds(cx.tree, cx.node_id, bounds, Edges::all(0.))?;
        let clip = rect_parts(bounds);
        let mut target = if cover {
            SharedElementGeometry::cover(clip, art)
        } else {
            let scale = (clip[2] / art[0]).min(clip[3] / art[1]);
            let (w, h) = (art[0] * scale, art[1] * scale);
            SharedElementGeometry {
                clip,
                content: [
                    clip[0] + (clip[2] - w) * 0.5,
                    clip[1] + (clip[3] - h) * 0.5,
                    w,
                    h,
                ],
            }
        };
        target.clip = rect_parts(visible);
        let mut flight = self.0.borrow_mut();
        let key = plico::Key::from(0_u64);
        let now = cx.now();
        let geometry = match (flight.geometry, flight.spring) {
            (Some(from), Some(spring)) => {
                let frame = flight.motion.sample_at(
                    now,
                    cx.display_preferences().reduce_motion,
                    key,
                    from,
                    target,
                    Animation {
                        spring,
                        ..Animation::SMOOTH
                    },
                )?;
                if frame.active {
                    cx.repaint_next_frame();
                } else {
                    flight.spring = None;
                }
                frame.geometry
            }
            _ => {
                flight.spring = None;
                flight.motion.place(key, target, now);
                target
            }
        };
        flight.geometry = Some(geometry);
        let to_rect = |[x, y, w, h]: [f32; 4]| {
            Rect::new(
                f64::from(x),
                f64::from(y),
                f64::from(x) + f64::from(w),
                f64::from(y) + f64::from(h),
            )
        };
        flight
            .spring
            .map(|_| (to_rect(geometry.clip), to_rect(geometry.content)))
    }
}

fn rect_parts(bounds: Rect) -> [f32; 4] {
    [
        bounds.x0 as f32,
        bounds.y0 as f32,
        bounds.width() as f32,
        bounds.height() as f32,
    ]
}
