//! Reuse the overlapping pixels of a translated opaque scrollport.
use super::{Renderer, Target};
use kurbo::{Affine, Rect, Shape};
use plico_renderer::damage::{DamageRegion, SceneDamageTracker};
use plico_renderer::paint::prepared::PreparedCommands;
use plico_renderer::{PaintCommand, PaintShape, PrimitiveShape, Scene};
use std::ops::Range;

const SCRATCH_BUDGET_BYTES: u64 = 32 * 1024 * 1024;

pub(crate) struct ScrollFrame {
    source: Scene,
    body: Range<usize>,
    close: usize,
    retained: Option<(Scene, [f64; 2])>,
    port: [u32; 4],
    overlay_insets: [u32; 3],
    offset: [f64; 2],
    size: [u32; 2],
    background: [f32; 4],
}

impl ScrollFrame {
    pub(crate) fn new(
        scene: &Scene,
        size: [u32; 2],
        background: [f32; 4],
        damage: Option<&SceneDamageTracker>,
        submitted: Option<&Self>,
    ) -> Option<Self> {
        let bounds =
            |index| damage.map_or(DamageRegion::Full, |tracker| tracker.command_bounds(index));
        Self::from_scene(
            scene,
            size,
            background,
            damage.is_some().then_some(&bounds),
            submitted,
        )
    }

    pub(crate) fn from_nested_scroll(
        scene: &Scene,
        commands: &PreparedCommands,
        size: [u32; 2],
        background: [f32; 4],
        damage: &SceneDamageTracker,
        submitted: Option<&Self>,
    ) -> Option<Self> {
        let scene = scene.project_scroll_paint()?;
        // Replay may retain an identity fragment. Its conservative ink is a
        // bound for every expanded command in that same range.
        let mut ends = Vec::with_capacity(commands.len());
        let mut end = 0;
        for index in 0..commands.len() {
            end += match commands.get(index)? {
                PaintCommand::Fragment { scene, .. } => scene.expanded_command_count(),
                _ => 1,
            };
            ends.push(end);
        }
        if end != scene.commands.len() {
            return None;
        }
        let bounds = |index| damage.command_bounds(ends.partition_point(|&end| end <= index));
        Self::from_scene(&scene, size, background, Some(&bounds), submitted)
    }

    fn from_scene(
        scene: &Scene,
        size: [u32; 2],
        background: [f32; 4],
        damage: Option<&dyn Fn(usize) -> DamageRegion>,
        submitted: Option<&Self>,
    ) -> Option<Self> {
        let commands = &scene.commands[..];
        let (start, overlay, horizontal_overlay, close, offset, retained) =
            if let Some(hint) = scene.scroll_paint() {
                (
                    hint.clip,
                    hint.overlay,
                    hint.horizontal_overlay,
                    hint.close,
                    hint.offset,
                    None,
                )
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
                    start + 2,
                    [x, y],
                    Some((content.clone(), [a, d])),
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
        // Independence is a property of the immutable local commands.
        // A submitted frame already checked this exact retained fragment.
        let checked_body = retained
            .as_ref()
            .zip(submitted.and_then(|frame| frame.retained.as_ref()))
            .is_some_and(|((current, _), (previous, _))| current.shares_commands_with(previous));
        if background[3] != 1.
            || !offset.iter().all(|offset| offset.is_finite())
            || (!checked_body && !independent(commands.get(body.clone())?))
            || !static_span(commands, 0..start, rect, true, damage)
            || !static_span(commands, close + 1..commands.len(), rect, false, damage)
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

        // Exclude both frames' scrollbar coverage, including its AA fringe.
        // The vertical bar may occupy either side in a right-to-left viewport.
        let mut overlay_insets = [0_u32; 3];
        for (index, command) in commands.get(overlay..close)?.iter().enumerate() {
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
            if !bounds.is_finite() {
                return None;
            }
            let bounds = bounds.inflate(1., 1.).intersect(rect);
            if bounds.is_zero_area() {
                continue;
            }
            let (side, extent) = if overlay + index >= horizontal_overlay {
                (2, y1 - bounds.y0)
            } else if bounds.x0 - x0 < x1 - bounds.x1 {
                (0, bounds.x1 - x0)
            } else {
                (1, x1 - bounds.x0)
            };
            overlay_insets[side] = overlay_insets[side].max(extent.ceil() as u32);
        }
        Some(Self {
            source: scene.clone(),
            body,
            close,
            retained,
            port: [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32],
            overlay_insets,
            offset,
            size,
            background,
        })
    }

    pub(crate) fn shift_from(&self, previous: &Self) -> Option<ScrollShift> {
        let delta = [
            self.offset[0] - previous.offset[0],
            self.offset[1] - previous.offset[1],
        ];
        if self.port != previous.port
            || self.size != previous.size
            || self.background != previous.background
            || delta == [0., 0.]
            || !same_static_commands(
                &self.source.commands[..self.body.start - 1],
                &previous.source.commands[..previous.body.start - 1],
            )
            || !same_static_commands(
                &self.source.commands[self.close + 1..],
                &previous.source.commands[previous.close + 1..],
            )
        {
            return None;
        }
        let overlay_insets = std::array::from_fn(|side| {
            self.overlay_insets[side].max(previous.overlay_insets[side])
        });
        let [left, right, bottom] = overlay_insets;
        let [x, y, width, height] = self.port;
        let width = width.checked_sub(left.checked_add(right)?)?;
        let height = height.checked_sub(bottom)?;
        let port = [x + left, y, width, height];
        for (axis, extent) in delta.into_iter().zip([width, height]) {
            if extent == 0 || axis.fract() != 0. || axis.abs() * 4. > f64::from(extent) {
                return None;
            }
        }
        if u64::from(port[2]) * u64::from(port[3]) * 4 > SCRATCH_BUDGET_BYTES {
            return None;
        }
        let moved = match (&self.retained, &previous.retained) {
            (Some((content, basis)), Some((old, old_basis))) => {
                basis == old_basis && content.shares_commands_with(old)
            }
            (None, None) => {
                let old = &previous.source.commands[previous.body.clone()];
                let new = &self.source.commands[self.body.clone()];
                let shift = Affine::translate((delta[0], delta[1]));
                old.len() == new.len()
                    && old
                        .iter()
                        .zip(new)
                        .all(|(old, new)| super::scroll_compare::translated(old, new, shift))
            }
            _ => false,
        };
        moved.then_some(ScrollShift {
            port,
            delta: delta.map(|axis| axis as i32),
            overlay_insets,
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

fn covers_port(rect: Rect, port: Rect) -> bool {
    (rect.contains_rect(port)
        && [rect.x0, rect.y0, rect.x1, rect.y1]
            .iter()
            .all(|edge| edge.fract() == 0.))
        || (rect.width() >= 2. && rect.height() >= 2. && rect.inset(-1.).contains_rect(port))
}

fn static_span(
    commands: &[PaintCommand],
    range: Range<usize>,
    port: Rect,
    background: bool,
    damage: Option<&dyn Fn(usize) -> DamageRegion>,
) -> bool {
    range.into_iter().all(|index| {
        let command = &commands[index];
        if static_fill(command, port, background) {
            return true;
        }
        let Some(damage) = damage else {
            return false;
        };
        let outside = || !damage(index).intersects(DamageRegion::Rect(port));
        match command {
            PaintCommand::PushClip { transform, clip } => {
                // A clip crossing the port can vary the coverage of copied pixels.
                axis_rect(*transform, clip.bounding_box()).is_some_and(|bounds| {
                    bounds.is_finite() && bounds.inflate(1., 1.).intersect(port).is_zero_area()
                }) || rectangular_shape(clip)
                    .and_then(|rect| axis_rect(*transform, rect))
                    .is_some_and(|rect| covers_port(rect, port))
            }
            // Isolated layers are rejected, so every pop closes a clip.
            PaintCommand::PopLayer => true,
            PaintCommand::Fill { .. }
            | PaintCommand::Stroke { .. }
            | PaintCommand::Paragraph { .. }
            | PaintCommand::MovingParagraph { .. }
            | PaintCommand::GlyphRun { .. }
            | PaintCommand::BoxShadow { .. }
            | PaintCommand::InsetBoxShadow { .. }
            | PaintCommand::FilteredPicture { .. }
            | PaintCommand::Svg { .. } => outside(),
            _ => false,
        }
    })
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
    rect.inflate(1., 1.).intersect(port).is_zero_area() || (background && covers_port(rect, port))
}

fn same_static_commands(current: &[PaintCommand], previous: &[PaintCommand]) -> bool {
    fn expanded(commands: &[PaintCommand]) -> impl Iterator<Item = &PaintCommand> {
        let mut current = commands.iter();
        let mut parents = Vec::new();
        std::iter::from_fn(move || {
            loop {
                match current.next() {
                    Some(PaintCommand::Fragment { scene, transform })
                        if *transform == Affine::IDENTITY =>
                    {
                        parents.push(std::mem::replace(&mut current, scene.commands.iter()));
                    }
                    Some(command) => return Some(command),
                    None => current = parents.pop()?,
                }
            }
        })
    }

    // Preserve painter order while ignoring identity fragment boundaries.
    current == previous || expanded(current).eq(expanded(previous))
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
                && clip.as_ref().is_none_or(|clip| {
                    rectangular_shape(clip)
                        .is_some_and(|rect| axis_rect(*transform, rect).is_some())
                })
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
    delta: [i32; 2],
    overlay_insets: [u32; 3],
}

impl ScrollShift {
    pub(crate) fn repaint_regions(self) -> Vec<[u32; 4]> {
        let mut regions = Vec::with_capacity(5);
        let mut remaining = self.port;
        for (axis, delta) in self.delta.into_iter().enumerate() {
            if delta == 0 {
                continue;
            }
            let distance = delta.unsigned_abs();
            let mut exposed = remaining;
            exposed[axis + 2] = distance;
            remaining[axis + 2] -= distance;
            if delta < 0 {
                exposed[axis] += remaining[axis + 2];
            } else {
                remaining[axis] += distance;
            }
            regions.push(exposed);
        }

        let [x, y, width, height] = self.port;
        let [left, right, bottom] = self.overlay_insets;
        if left > 0 {
            regions.push([x - left, y, left, height + bottom]);
        }
        if right > 0 {
            regions.push([x + width, y, right, height + bottom]);
        }
        if bottom > 0 {
            regions.push([x, y + height, width, bottom]);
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
        let [dx, dy] = shift.delta;
        let source_start = [
            x + dx.saturating_neg().max(0) as u32,
            y + dy.saturating_neg().max(0) as u32,
        ];
        let destination_start = [x + dx.max(0) as u32, y + dy.max(0) as u32];
        let overlap = wgpu::Extent3d {
            width: width - dx.unsigned_abs(),
            height: height - dy.unsigned_abs(),
            ..size
        };
        encoder.copy_texture_to_texture(
            at(texture, source_start[0], source_start[1]),
            at(scratch, 0, 0),
            overlap,
        );
        encoder.copy_texture_to_texture(
            at(scratch, 0, 0),
            at(texture, destination_start[0], destination_start[1]),
            overlap,
        );
        self.batch_stats.scroll_copy_pixels = u64::from(overlap.width) * u64::from(overlap.height);
        tracing::trace!(target: "plico::perf", width, height, dx, dy, "wgpu scroll shift");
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
