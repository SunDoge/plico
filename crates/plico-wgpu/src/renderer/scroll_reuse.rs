//! Reuse the overlapping pixels of a translated opaque scrollport.
use super::{Renderer, Target};
use kurbo::{Affine, Rect, Shape};
use plico_renderer::{PaintCommand, PaintShape, PrimitiveShape, Scene};
use std::ops::Range;

const SCRATCH_BUDGET_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) struct ScrollFrame {
    source: Scene,
    body: Range<usize>,
    close: usize,
    retained: Option<(Scene, [f64; 3])>,
    port: [u32; 4],
    overlay_left: u32,
    offset: f64,
    size: [u32; 2],
    background: [f32; 4],
}

impl ScrollFrame {
    pub(crate) fn new(scene: &Scene, size: [u32; 2], background: [f32; 4]) -> Option<Self> {
        let commands = &scene.commands[..];
        let (start, overlay, close, offset, retained) = if let Some(hint) = scene.scroll_paint() {
            (hint.clip, hint.overlay, hint.close, hint.offset, None)
        } else {
            let start = commands
                .iter()
                .position(|command| matches!(command, PaintCommand::PushClip { .. }))?;
            let PaintCommand::Fragment {
                scene: content,
                transform,
            } = commands.get(start + 1)?
            else {
                return None;
            };
            let [a, b, c, d, x, y] = transform.as_coeffs();
            if b != 0.
                || c != 0.
                || a <= 0.
                || d <= 0.
                || ![a, d, x, y].iter().all(|v| v.is_finite())
            {
                return None;
            }
            (
                start,
                start + 2,
                start + 2,
                y,
                Some((content.clone(), [a, d, x])),
            )
        };
        let PaintCommand::PushClip { transform, clip } = commands.get(start)? else {
            return None;
        };
        let PaintCommand::PopLayer = commands.get(close)? else {
            return None;
        };
        let rect = rectangular_shape(clip)?;
        let surface = Rect::new(0., 0., f64::from(size[0]), f64::from(size[1]));
        let rect = axis_rect(*transform, rect)?.intersect(surface);
        let body = start + 1..overlay;
        if background[3] != 1.
            || !offset.is_finite()
            || !independent(commands.get(body.clone())?)
            || !commands[..start]
                .iter()
                .all(|cmd| static_fill(cmd, rect, true))
            || !commands[close + 1..]
                .iter()
                .all(|cmd| static_fill(cmd, rect, false))
        {
            return None;
        }
        let Rect { x0, y0, x1, y1 } = rect;
        if [x0, y0, x1, y1]
            .iter()
            .any(|v| !v.is_finite() || v.fract() != 0.)
            || x0 >= x1
            || y0 >= y1
        {
            return None;
        }

        // Scrollbar paint is not part of the vertically translated body.
        // Exclude its full horizontal reach and replay that side every frame.
        let mut overlay_left = x1;
        for command in commands.get(overlay..close)? {
            let PaintCommand::Fill {
                transform,
                shape,
                brush: peniko::Brush::Solid(_),
                ..
            } = command
            else {
                return None;
            };
            let bounds = axis_rect(*transform, shape.bounding_box())?;
            overlay_left = overlay_left.min((bounds.x0 - 1.).floor());
        }
        if overlay_left < x0 {
            return None;
        }
        Some(Self {
            source: scene.clone(),
            body,
            close,
            retained,
            port: [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32],
            overlay_left: overlay_left as u32,
            offset,
            size,
            background,
        })
    }

    pub(crate) fn shift_from(&self, previous: &Self) -> Option<ScrollShift> {
        let [x, _, width, height] = self.port;
        let delta = self.offset - previous.offset;
        if self.port != previous.port
            || self.size != previous.size
            || self.background != previous.background
            || self.source.commands[..self.body.start - 1]
                != previous.source.commands[..previous.body.start - 1]
            || self.source.commands[self.close + 1..]
                != previous.source.commands[previous.close + 1..]
            || delta == 0.
            || delta.fract() != 0.
            || delta.abs() * 4. > f64::from(height)
        {
            return None;
        }
        let moved = match (&self.retained, &previous.retained) {
            (Some((content, basis)), Some((old, old_basis))) => {
                basis == old_basis && content.shares_commands_with(old)
            }
            (None, None) => {
                let old = &previous.source.commands[previous.body.clone()];
                let new = &self.source.commands[self.body.clone()];
                let shift = Affine::translate((0., delta));
                old.len() == new.len()
                    && old
                        .iter()
                        .zip(new)
                        .all(|(old, new)| super::scroll_compare::translated(old, new, shift))
            }
            _ => false,
        };
        let copy_width = self.overlay_left.min(previous.overlay_left) - x;
        if !moved
            || copy_width == 0
            || u64::from(copy_width) * u64::from(height) * 4 > SCRATCH_BUDGET_BYTES
        {
            return None;
        }
        let mut port = self.port;
        port[2] = copy_width;
        Some(ScrollShift {
            port,
            delta: delta as i32,
            overlay_width: width - copy_width,
        })
    }
}

fn axis_rect(transform: Affine, rect: Rect) -> Option<Rect> {
    let [a, b, c, d, x, y] = transform.as_coeffs();
    (a > 0. && d > 0. && b == 0. && c == 0. && [a, d, x, y].iter().all(|v| v.is_finite()))
        .then(|| transform.transform_rect_bbox(rect))
}

fn rectangular_shape(shape: &PaintShape) -> Option<Rect> {
    match shape.primitive()? {
        PrimitiveShape::Rect(rect) => Some(rect),
        PrimitiveShape::RoundedRect(rect) if rect.radii() == 0.0.into() => Some(rect.rect()),
        _ => None,
    }
}

// Background fills either cover the entire port with one color or cannot
// affect the copied pixels. Overlays must be outside the port, including AA.
fn static_fill(command: &PaintCommand, port: Rect, background: bool) -> bool {
    if let PaintCommand::Fragment { scene, transform } = command
        && *transform == Affine::IDENTITY
    {
        return scene
            .commands
            .iter()
            .all(|child| static_fill(child, port, background));
    }
    let PaintCommand::Fill {
        transform,
        shape,
        brush: peniko::Brush::Solid(_),
        ..
    } = command
    else {
        return false;
    };
    let Some(rect) = rectangular_shape(shape) else {
        return false;
    };
    let Some(rect) = axis_rect(*transform, rect) else {
        return false;
    };
    rect.inflate(1., 1.).intersect(port).is_zero_area()
        || (background
            && ((rect.contains_rect(port)
                && [rect.x0, rect.y0, rect.x1, rect.y1]
                    .iter()
                    .all(|edge| edge.fract() == 0.))
                || (rect.width() >= 2.
                    && rect.height() >= 2.
                    && rect.inset(-1.).contains_rect(port))))
}

fn independent(commands: &[PaintCommand]) -> bool {
    let mut depth = 0;
    for command in commands {
        match command {
            PaintCommand::PushClip { .. } => depth += 1,
            // A rectangular opacity group depends only on the children
            // that translate with it. Other composites keep normal replay.
            PaintCommand::PushLayer {
                blend,
                alpha,
                transform,
                clip,
                filter: None,
            } if blend.mix == peniko::Mix::Normal
                && blend.compose == peniko::Compose::SrcOver
                && (0. ..=1.).contains(alpha)
                && rectangular_shape(clip)
                    .is_some_and(|rect| axis_rect(*transform, rect).is_some())
                && transform.as_coeffs()[0] == transform.as_coeffs()[3] =>
            {
                depth += 1;
            }
            PaintCommand::PopLayer if depth > 0 => depth -= 1,
            PaintCommand::PopLayer
            | PaintCommand::ExternalSurface { .. }
            | PaintCommand::Shader { .. }
            | PaintCommand::PushLayer { .. }
            | PaintCommand::Erase { .. } => return false,
            PaintCommand::Fragment { scene, .. } if !independent(&scene.commands) => return false,
            _ => {}
        }
    }
    depth == 0
}

#[derive(Clone, Copy)]
pub(crate) struct ScrollShift {
    port: [u32; 4],
    delta: i32,
    overlay_width: u32,
}

impl ScrollShift {
    pub(crate) fn repaint_regions(self) -> Vec<[u32; 4]> {
        let [x, y, width, height] = self.port;
        let rows = self.delta.unsigned_abs();
        let mut regions = vec![[
            x,
            if self.delta > 0 { y } else { y + height - rows },
            width,
            rows,
        ]];
        if self.overlay_width > 0 {
            regions.push([x + width, y, self.overlay_width, height]);
        }
        regions
    }
}

#[derive(Default)]
pub(crate) struct ScrollReuse {
    pub(crate) enabled: bool,
    pub(crate) submitted: Option<ScrollFrame>,
    pub(crate) pending: Option<ScrollFrame>,
    scratch: Option<wgpu::Texture>,
}

impl ScrollReuse {
    pub(crate) fn invalidate(&mut self) {
        self.submitted = None;
        self.pending = None;
    }

    pub(super) fn trim(&mut self) {
        self.scratch = None;
        self.invalidate();
    }
}

impl Renderer {
    pub(crate) fn can_copy_scroll_target(&self, size: [u32; 2]) -> bool {
        self.source == crate::DEFAULT_MATERIAL
            && self
                .target
                .as_ref()
                .is_some_and(|target| target.size == size)
    }

    pub(super) fn encode_scroll_shift(
        &mut self,
        shift: ScrollShift,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let Target { texture, .. } = self.target.as_ref().expect("shift has a retained target");
        let [x, y, width, height] = shift.port;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        if self
            .scroll_reuse
            .scratch
            .as_ref()
            .is_none_or(|scratch| scratch.size() != size)
        {
            self.scroll_reuse.scratch =
                Some(self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Plico scroll overlap"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    #[cfg(not(plico_wgpu_30))]
                    texture_binding_view_dimension: None,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                }));
        }
        let scratch = self.scroll_reuse.scratch.as_ref().unwrap();
        let overlap = wgpu::Extent3d {
            height: height - shift.delta.unsigned_abs(),
            ..size
        };
        encoder.copy_texture_to_texture(
            at(texture, x, y + (-shift.delta).max(0) as u32),
            at(scratch, 0, 0),
            overlap,
        );
        encoder.copy_texture_to_texture(
            at(scratch, 0, 0),
            at(texture, x, y + shift.delta.max(0) as u32),
            overlap,
        );
        self.batch_stats.scroll_copy_pixels = u64::from(width) * u64::from(overlap.height);
        tracing::trace!(target: "plico::perf", width, height, delta = shift.delta, "wgpu scroll shift");
    }
}

fn at(texture: &wgpu::Texture, x: u32, y: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    }
}
