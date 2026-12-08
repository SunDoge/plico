//! Spring-grid deformation based on rit3zh/glass-reflection-android (MIT).
//! Source revision e0eeeedb1cd0d2767265d65e5ef8174eb8c93f01.
//! See third_party/glass-reflection-android-LICENSE.

use crate::{Color, ShaderAsset, Theme, UiContext};
use std::time::Duration;

const GRID: usize = 7;
const NODES: usize = GRID * GRID;
const STEP: f32 = 1. / 120.;
const SHADER: ShaderAsset =
    crate::shader_asset!("../../assets/materials/cloth.wgsl").read_backdrop();

/// Fixed-step spring grid for a draggable sheet. Use the host frame clock.
#[derive(Clone, PartialEq)]
pub struct ClothMotion {
    displacement: [[f32; 3]; NODES],
    velocity: [[f32; 3]; NODES],
    anchor: Option<[f32; 2]>,
    last: Option<Duration>,
    carry: f32,
}

impl Default for ClothMotion {
    fn default() -> Self {
        Self {
            displacement: [[0.; 3]; NODES],
            velocity: [[0.; 3]; NODES],
            anchor: None,
            last: None,
            carry: 0.,
        }
    }
}

impl ClothMotion {
    /// Advance with a pointer in logical pixels relative to the sheet center.
    /// Pass `None` to release the sheet and let it settle.
    pub fn advance(&mut self, now: Duration, pointer: Option<[f32; 2]>, card: [f32; 2]) {
        if card.into_iter().any(|size| !size.is_finite() || size < 1.) {
            *self = Self::default();
            return;
        }
        let pointer = pointer.filter(|point| point.iter().all(|value| value.is_finite()));
        if pointer.is_none() && !self.is_active() {
            return;
        }
        let anchor = pointer.map(|point| *self.anchor.get_or_insert(point));
        self.anchor = anchor;
        let elapsed = self.last.replace(now).map_or(STEP, |last| {
            now.saturating_sub(last).as_secs_f32().min(0.05)
        });
        self.carry += elapsed;
        while self.carry >= STEP {
            self.step(pointer.zip(anchor), card);
            self.carry -= STEP;
        }
        if anchor.is_none()
            && self.displacement.iter().flatten().all(|v| v.abs() < 0.025)
            && self.velocity.iter().flatten().all(|v| v.abs() < 0.25)
        {
            *self = Self::default();
        }
    }

    fn step(&mut self, drag: Option<([f32; 2], [f32; 2])>, card: [f32; 2]) {
        for y in 0..GRID {
            for x in 0..GRID {
                let index = y * GRID + x;
                let uv = [x as f32 / (GRID - 1) as f32, y as f32 / (GRID - 1) as f32];
                let point = [(uv[0] - 0.5) * card[0], (uv[1] - 0.5) * card[1]];
                let edge = (uv[0] - 0.5).abs().max((uv[1] - 0.5).abs()) * 2.;
                let stiffness = 145. - 75. * edge;
                let force = drag.map_or([0.; 3], |(pointer, anchor)| {
                    let x = point[0] - anchor[0];
                    let y = point[1] - anchor[1];
                    let weight = (-(x * x + y * y) / (card[0] * card[0] * 0.095)).exp();
                    let dx = (pointer[0] - anchor[0]).clamp(-90., 90.);
                    let dy = (pointer[1] - anchor[1]).clamp(-90., 90.);
                    let lift = (12. + dx.hypot(dy) * 0.44).min(56.);
                    let ripple = ((x * dx + y * dy) / 3200.).sin();
                    [
                        weight * dx * 94.,
                        weight * dy * 94.,
                        weight * (lift + ripple * 16.) * 180.,
                    ]
                });
                let neighbors = [
                    (x > 0).then(|| index - 1),
                    (x + 1 < GRID).then(|| index + 1),
                    (y > 0).then(|| index - GRID),
                    (y + 1 < GRID).then(|| index + GRID),
                ];
                for (axis, force) in force.into_iter().enumerate() {
                    let value = self.displacement[index][axis];
                    let laplacian: f32 = neighbors
                        .into_iter()
                        .flatten()
                        .map(|other| self.displacement[other][axis] - value)
                        .sum();
                    let velocity = &mut self.velocity[index][axis];
                    *velocity +=
                        STEP * (force - stiffness * value + 220. * laplacian - 8. * *velocity);
                }
            }
        }
        for (offset, velocity) in self.displacement.iter_mut().zip(self.velocity.iter_mut()) {
            for (value, speed) in offset.iter_mut().zip(velocity) {
                *value += *speed * STEP;
                if value.abs() > 44. {
                    *value = value.clamp(-44., 44.);
                    *speed *= 0.25;
                }
            }
        }
    }

    /// Whether the sheet is being held or is still settling after release.
    pub fn is_active(&self) -> bool {
        self.last.is_some()
    }

    /// Advance on the UI clock, honour reduced motion, and request frames while active.
    pub fn update(&mut self, cx: &mut UiContext, pointer: Option<[f32; 2]>, size: [f32; 2]) {
        if cx.display_preferences().reduce_motion {
            *self = Self::default();
        } else {
            self.advance(cx.now(), pointer, size);
            if self.is_active() {
                cx.request_animation_frame();
            }
        }
    }
}

/// Geometry and appearance for a centered cloth surface. All lengths are logical pixels.
#[derive(Clone, Copy)]
pub struct ClothSurface {
    stage: [f32; 2],
    sheet: [f32; 2],
    background: Color,
    rotation: f32,
    radius: f32,
    visible_x: Option<[f32; 2]>,
}

/// Renderer-facing geometry and uniforms for a cloth draw.
pub struct ClothRender {
    pub stage: [f32; 2],
    pub sheet: [f32; 2],
    pub values: [f32; (NODES + 3) * 4],
}

impl ClothSurface {
    /// Create a surface with room in the stage for the sheet to move.
    /// The stage backdrop should be opaque and match `background` behind the sheet.
    pub const fn new(stage: [f32; 2], sheet: [f32; 2], background: Color) -> Self {
        Self {
            stage,
            sheet,
            background,
            rotation: 0.,
            radius: 0.,
            visible_x: None,
        }
    }

    /// Resting rotation in radians.
    pub const fn rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    pub const fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Supply the parent clip's horizontal interval in stage coordinates.
    /// Rotation tapers next to a clipped edge where source pixels are unavailable.
    pub const fn visible_x(mut self, left: f32, right: f32) -> Self {
        self.visible_x = Some([left, right]);
        self
    }

    /// The shared backdrop shader for the cloth stage.
    pub const fn shader() -> ShaderAsset {
        SHADER
    }

    /// Resolve geometry and uniforms for any retained host.
    pub fn render(self, motion: &ClothMotion, theme: &Theme) -> Option<ClothRender> {
        if self
            .stage
            .into_iter()
            .chain(self.sheet)
            .any(|size| !size.is_finite() || size < 1.)
        {
            return None;
        }
        Some(ClothRender {
            stage: self.stage,
            sheet: self.sheet,
            values: self.uniforms(motion, theme.resolve(self.background)),
        })
    }

    fn uniforms(self, cloth: &ClothMotion, background: u32) -> [f32; (NODES + 3) * 4] {
        let mut values = [0.; (NODES + 3) * 4];
        values[0..3]
            .copy_from_slice(&[16, 8, 0].map(|shift| ((background >> shift) & 255) as f32 / 255.));
        values[4..6].copy_from_slice(&self.sheet);
        values[6] = if self.rotation.is_finite() {
            self.rotation
        } else {
            0.
        };
        values[7] = f32::from(cloth.is_active());
        values[8] = self
            .radius
            .clamp(0., self.sheet[0].min(self.sheet[1]) * 0.5);
        if !values[8].is_finite() {
            values[8] = 0.;
        }
        if let Some([left, right]) = self.visible_x {
            values[9] = if left > 0. { 1. + left } else { 0. };
            values[10] = if right < self.stage[0] {
                1. + right
            } else {
                0.
            };
        }
        for (block, offset) in values[12..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(cloth.displacement)
        {
            block[..3].copy_from_slice(&offset);
        }
        values
    }
}

/// Draw content in a clipped sheet, then deform it with the scene-backed cloth material.
/// The parent establishes a coordinate space of the configured stage size.
/// Input hit testing follows the undeformed layout, including during a drag.
#[crate::component]
pub fn cloth_surface(
    cx: &mut UiContext,
    surface: ClothSurface,
    motion: &ClothMotion,
    content: impl FnOnce(&mut UiContext),
) {
    let Some(ClothRender {
        stage,
        sheet,
        values,
    }) = surface.render(motion, &cx.theme())
    else {
        return;
    };
    super::column(cx)
        .absolute((stage[0] - sheet[0]) * 0.5, (stage[1] - sheet[1]) * 0.5)
        .width(sheet[0])
        .height(sheet[1])
        .clip(true)
        .children(content);
    super::shader(cx, &ClothSurface::shader())
        .absolute(0., 0.)
        .width(stage[0])
        .height(stage[1])
        .values(&values);
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: [f32; 2] = [152., 160.];

    #[test]
    fn dragging_folds_the_grid_and_release_restores_rest_shape() {
        let mut cloth = ClothMotion::default();
        cloth.advance(Duration::ZERO, Some([32., 0.]), CARD);
        for frame in 1..18 {
            cloth.advance(Duration::from_millis(frame * 8), Some([86., 44.]), CARD);
        }
        let displaced = cloth.displacement[GRID * 3 + 4];
        assert!(displaced[0] > 12. && displaced[2] > 8., "{displaced:?}");
        assert!(displaced[0] > cloth.displacement[0][0]);
        for frame in 18..300 {
            if !cloth.is_active() {
                break;
            }
            cloth.advance(Duration::from_millis(frame * 8), None, CARD);
        }
        assert!(cloth == ClothMotion::default());
    }
}
