//! Contiguous command runs for backends that replay expanded paint streams.

use super::{Affine, Arc, CommandBuffer, PaintCommand, Scene, ink::BLOCK};
use kurbo::{Shape, Vec2};
use std::sync::Weak;

// Amortize the per-run preparation and lookup over more than a few draws.
const MIN_PROJECTED_COMMANDS: usize = 16;

/// An expanded command stream with an optional immutable prefix borrowed from
/// an earlier frame. The suffix remains contiguous for clip and layer replay.
#[derive(Clone, Default)]
pub struct PreparedCommands {
    leading: Option<(CommandBuffer, usize)>,
    tail: CommandBuffer,
    spans: Arc<[Arc<ProjectedSpan>]>,
}

// Disjoint ranges in our own tail. Never retain an older frame.
struct ProjectedSpan {
    replayable: bool,
    needs_damage_scan: bool,
    source: Scene,
    transform: Affine,
    range: std::ops::Range<usize>,
}

// A backdrop can share prepared geometry, but must still participate in damage.
fn replayable(commands: &[PaintCommand]) -> bool {
    commands.iter().all(|command| {
        if let PaintCommand::PushLayer { blend, filter, .. } = command {
            return filter.is_none() && *blend == peniko::BlendMode::default();
        }
        matches!(
            command,
            PaintCommand::PushClip { .. }
                | PaintCommand::Shader { .. }
                | PaintCommand::PopLayer
                | PaintCommand::Svg { .. }
                | PaintCommand::FilteredPicture { .. }
                | PaintCommand::GlyphRun { .. }
                | PaintCommand::Paragraph { .. }
                | PaintCommand::MovingParagraph { .. }
                | PaintCommand::BoxShadow { .. }
                | PaintCommand::InsetBoxShadow { .. }
                | PaintCommand::Fill {
                    brush: peniko::Brush::Solid(_) | peniko::Brush::Image(_),
                    ..
                }
                | PaintCommand::Stroke {
                    brush: peniko::Brush::Solid(_),
                    ..
                }
        )
    })
}

struct Identity {
    leading: Option<(Weak<super::CommandStorage>, usize)>,
    tail: Weak<super::CommandStorage>,
}

/// Witness that a prefix was compared against these exact command snapshots.
pub struct MatchingFillPrefix {
    previous: Identity,
    current: Identity,
    len: usize,
}

impl MatchingFillPrefix {
    pub fn count(&self) -> usize {
        self.len
    }

    pub(crate) fn matches(&self, previous: &PreparedCommands, current: &PreparedCommands) -> bool {
        previous.matches(&self.previous) && current.matches(&self.current)
    }
}

impl From<&Scene> for PreparedCommands {
    fn from(scene: &Scene) -> Self {
        Self {
            leading: None,
            tail: scene.commands.clone(),
            spans: Default::default(),
        }
    }
}

impl PreparedCommands {
    /// Expand the current source, sharing its leading fills when the
    /// previous prepared stream came from the supplied source snapshot.
    pub fn expand(
        scene: &Scene,
        previous: Option<(&Scene, &Self, std::ops::RangeInclusive<usize>)>,
    ) -> Self {
        Self::expand_for_replay(scene, previous, false)
    }

    pub fn expand_for_replay(
        scene: &Scene,
        previous: Option<(&Scene, &Self, std::ops::RangeInclusive<usize>)>,
        retain_runs: bool,
    ) -> Self {
        if scene.text_motion == Vec2::ZERO
            && !scene
                .commands
                .iter()
                .any(|command| matches!(command, PaintCommand::Fragment { .. }))
        {
            return Self::from(scene);
        }
        let leading = previous
            .as_ref()
            .and_then(|(previous_source, previous, range)| {
                let (buffer, len) = previous.first_buffer();
                let len = retained_prefix(scene, previous_source, (*range.end()).min(len));
                (len >= *range.start()).then(|| (buffer.clone(), len))
            });
        let skip = leading.as_ref().map_or(0, |(_, len)| *len);

        let (previous_source, last) = previous.map(|(source, old, _)| (source, old)).unzip();
        if retain_runs {
            let mut scan = ReplayProjection::new(skip, None);
            if scan.visit(scene, previous_source, Affine::IDENTITY, Vec2::ZERO) {
                let mut tail = Vec::with_capacity(last.map_or(0, |old| old.tail.len().min(512)));
                let mut projection = ReplayProjection::new(skip, Some(&mut tail));
                projection.last = last;
                projection.visit(scene, previous_source, Affine::IDENTITY, Vec2::ZERO);
                debug_assert_eq!(projection.skip, 0);
                return Self {
                    leading,
                    spans: projection.spans.into(),
                    tail: tail.into(),
                };
            }
        }
        if leading.is_some() {
            let mut tail = Vec::new();
            let mut skip = skip;
            expand_suffix(scene, Affine::IDENTITY, Vec2::ZERO, &mut skip, &mut tail);
            debug_assert_eq!(skip, 0);
            return Self {
                leading,
                spans: Default::default(),
                tail: tail.into(),
            };
        }
        Self::from(&scene.flattened())
    }

    /// Disjoint balanced ranges with identical source, placement and command offsets.
    #[doc(hidden)]
    pub fn shared_projections<'a>(
        &'a self,
        previous: &'a Self,
    ) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
        self.matching_spans(previous, false)
    }

    pub(crate) fn shared_damage_projections<'a>(
        &'a self,
        previous: &'a Self,
    ) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
        self.matching_spans(previous, true)
    }

    fn matching_spans<'a>(
        &'a self,
        previous: &'a Self,
        for_damage: bool,
    ) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
        let prefix = self.leading_slice().len();
        let mut prior = previous.spans.iter().peekable();
        self.spans.iter().filter_map(move |span| {
            if !span.replayable
                || (for_damage && span.needs_damage_scan)
                || prefix != previous.leading_slice().len()
            {
                return None;
            }
            while prior
                .peek()
                .is_some_and(|old| old.range.start < span.range.start)
            {
                prior.next();
            }
            prior
                .peek()
                .filter(|old| Arc::ptr_eq(old, span))
                .map(|_| prefix + span.range.start..prefix + span.range.end)
        })
    }

    fn first_buffer(&self) -> (&CommandBuffer, usize) {
        self.leading
            .as_ref()
            .map_or((&self.tail, self.tail.len()), |(buffer, len)| {
                (buffer, *len)
            })
    }

    fn leading_slice(&self) -> &[PaintCommand] {
        self.leading
            .as_ref()
            .map_or(&[], |(buffer, len)| &buffer[..*len])
    }

    pub fn len(&self) -> usize {
        self.leading_slice().len() + self.tail.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: usize) -> Option<&PaintCommand> {
        let leading = self.leading_slice();
        if index < leading.len() {
            leading.get(index)
        } else {
            self.tail.get(index - leading.len())
        }
    }

    pub fn iter_from(&self, index: usize) -> impl Iterator<Item = &PaintCommand> + Clone {
        let leading = self.leading_slice();
        leading[index.min(leading.len())..]
            .iter()
            .chain(&self.tail[index.saturating_sub(leading.len())..])
    }

    /// Every clip and layer starts in this suffix. The prefix contains fills only.
    pub fn contiguous_tail_from(&self, index: usize) -> &[PaintCommand] {
        &self.tail[index - self.leading_slice().len()..]
    }

    pub(crate) fn same_commands(&self, other: &Self) -> bool {
        if self.leading.is_none() && other.leading.is_none() {
            return self.tail.matches_retained(&other.tail);
        }
        let shared = self.shared_leading(other).max(other.shared_leading(self));
        self.len() == other.len() && self.iter_from(shared).eq(other.iter_from(shared))
    }

    pub fn matching_fill_prefix(&self, previous: &Self, limit: usize) -> MatchingFillPrefix {
        let shared = self.shared_leading(previous).min(limit);
        let len = shared
            + self
                .iter_from(shared)
                .zip(previous.iter_from(shared))
                .take(limit - shared)
                .take_while(|(current, old)| {
                    matches!(old, PaintCommand::Fill { .. }) && current == old
                })
                .count();
        MatchingFillPrefix {
            previous: previous.identity(),
            current: self.identity(),
            len,
        }
    }

    fn shared_leading(&self, other: &Self) -> usize {
        let Some((buffer, len)) = &self.leading else {
            return 0;
        };
        let (other_buffer, other_len) = other.first_buffer();
        if Arc::ptr_eq(&buffer.0, &other_buffer.0) {
            (*len).min(other_len)
        } else {
            0
        }
    }

    fn identity(&self) -> Identity {
        Identity {
            leading: self
                .leading
                .as_ref()
                .map(|(buffer, len)| (Arc::downgrade(&buffer.0), *len)),
            tail: Arc::downgrade(&self.tail.0),
        }
    }

    fn matches(&self, identity: &Identity) -> bool {
        if identity.tail.as_ptr() != Arc::as_ptr(&self.tail.0) {
            return false;
        }
        match (&self.leading, &identity.leading) {
            (Some((buffer, len)), Some((pointer, expected))) => {
                *len == *expected && pointer.as_ptr() == Arc::as_ptr(&buffer.0)
            }
            (None, None) => true,
            _ => false,
        }
    }
}

// Projection shares local runs at the root. Solid leading fills keep their
// lower-cost contiguous replay path. The same walk is used to probe and emit.
struct ReplayProjection<'a> {
    skip: usize,
    clips: Vec<Option<kurbo::Rect>>,
    last: Option<&'a PreparedCommands>,
    spans: Vec<Arc<ProjectedSpan>>,
    projecting: bool,
    output: Option<&'a mut Vec<PaintCommand>>,
}

fn outside_clip(transform: Affine, ink: kurbo::Rect, clip: kurbo::Rect) -> bool {
    let [xx, yx, xy, yy, dx, dy] = transform.as_coeffs();
    let bounds = if yx == 0. && xy == 0. {
        kurbo::Rect::new(
            xx * ink.x0 + dx,
            yy * ink.y0 + dy,
            xx * ink.x1 + dx,
            yy * ink.y1 + dy,
        )
        .abs()
    } else {
        transform.transform_rect_bbox(ink)
    };
    bounds.intersect(clip).is_zero_area()
}

impl<'a> ReplayProjection<'a> {
    fn new(skip: usize, output: Option<&'a mut Vec<PaintCommand>>) -> Self {
        Self {
            skip,
            last: None,
            projecting: false,
            spans: Default::default(),
            clips: Vec::new(),
            output,
        }
    }

    /// Stop probing once replay can retain or omit a run.
    fn visit(
        &mut self,
        scene: &Scene,
        previous: Option<&Scene>,
        transform: Affine,
        inherited_motion: Vec2,
    ) -> bool {
        let motion = scene.accumulated_text_motion(transform, inherited_motion);
        // Placement is already in the transform. Motion only changes glyph
        // sampling, so allow a physical pixel of fringe when culling ink.
        let ink_clip = |clip: kurbo::Rect| {
            if motion == Vec2::ZERO {
                clip
            } else {
                clip.inflate(1., 1.)
            }
        };
        let mut commands = scene.commands.iter().enumerate();
        while let Some((index, command)) = commands.next() {
            if scene.commands.len() >= BLOCK * 2
                && index.is_multiple_of(BLOCK)
                && self.skip == 0
                && let Some(Some(clip)) = self.clips.last()
                && let Some(ink) = scene.commands.block_ink(index)
                && outside_clip(transform, ink, ink_clip(*clip))
            {
                if self.output.is_none() {
                    return true;
                }
                commands.nth(BLOCK - 2);
                continue;
            }
            if let PaintCommand::Fragment {
                scene: child,
                transform: local,
            } = command
            {
                let expanded = child.commands.expanded_size();
                if self.skip >= expanded.commands {
                    self.skip -= expanded.commands;
                    continue;
                }
                let previous_child = previous.and_then(|scene| match scene.commands.get(index) {
                    Some(PaintCommand::Fragment { scene, .. }) => Some(scene),
                    _ => None,
                });
                let effective = transform * *local;
                if self.skip == 0
                    && child.text_motion == Vec2::ZERO
                    && let Some(Some(clip)) = self.clips.last()
                    && let Some(ink) = child.commands.ink()
                    && outside_clip(effective, ink, ink_clip(*clip))
                {
                    if self.output.is_none() {
                        return true;
                    }
                    continue;
                }
                // Keep an entire isolated layer body as a snapshot. Balanced
                // scopes cannot close the surrounding layer prematurely.
                let isolated_body = index > 0
                    && matches!(scene.commands[index - 1], PaintCommand::PushLayer { .. })
                    && matches!(scene.commands.get(index + 1), Some(PaintCommand::PopLayer))
                    && expanded.scope_depth == 0
                    && expanded.scope_floor == 0;
                // Keep flat clipped runs intact, but descend into nested
                // fragments so their own clips can reject offscreen content.
                let retain = self.skip == 0
                    && motion == Vec2::ZERO
                    && child.text_motion == Vec2::ZERO
                    && effective == Affine::IDENTITY
                    && (isolated_body
                        || self.clips.is_empty()
                            && (child.is_clipped_replay_run() && !expanded.has_fragments
                                || child.is_unclipped_replay_run()
                                    && (previous_child
                                        .is_some_and(|old| child.shares_commands_with(old))
                                        || (expanded.leading_fills < expanded.commands
                                            || expanded.has_image_fill)
                                            && !expanded.has_fragments)));
                if !retain {
                    // A balanced subtree outside any clip or layer has no
                    // inherited projection state beyond placement and motion.
                    // Keep sibling spans disjoint. A replayable range can also
                    // share prepared draws, but never frame-local GPU bindings.
                    if self.skip == 0
                        && motion == Vec2::ZERO
                        && self.clips.is_empty()
                        && !self.projecting
                        && expanded.commands >= MIN_PROJECTED_COMMANDS
                        && (!expanded.local_draws
                            || expanded.has_image_fill
                            || expanded.has_fragments)
                        && expanded.scope_depth == 0
                        && expanded.scope_floor == 0
                        && previous_child.is_some_and(|old| child.shares_commands_with(old))
                    {
                        let Some(out) = self.output.as_mut() else {
                            return true;
                        };
                        let start = out.len();
                        if let Some(old) = self.last
                            && let Ok(slot) = old
                                .spans
                                .binary_search_by_key(&start, |span| span.range.start)
                            && let span = &old.spans[slot]
                            && span.transform == effective
                            && child.shares_commands_with(&span.source)
                        {
                            out.extend_from_slice(&old.tail[span.range.clone()]);
                            self.spans.push(span.clone());
                            continue;
                        }
                        self.projecting = true;
                        self.visit(child, previous_child, effective, motion);
                        self.projecting = false;
                        let out = self.output.as_ref().unwrap();
                        if start < out.len() {
                            self.spans.push(Arc::new(ProjectedSpan {
                                replayable: replayable(&out[start..]),
                                needs_damage_scan: out[start..]
                                    .iter()
                                    .any(|c| matches!(c, PaintCommand::Shader { .. })),
                                source: child.clone(),
                                transform: effective,
                                range: start..out.len(),
                            }));
                        }
                        continue;
                    }
                    let visit_child = self.output.is_some()
                        || self.skip != 0
                        || self.clips.last().is_some_and(Option::is_some)
                        || expanded.has_clip
                        || expanded.scope_depth != 0
                        || !expanded.local_draws
                        || previous_child.is_some() && expanded.commands >= MIN_PROJECTED_COMMANDS;
                    if visit_child && self.visit(child, previous_child, effective, motion) {
                        return true;
                    }
                    continue;
                }
                if self.output.is_none() {
                    return true;
                }
            } else if self.skip != 0 {
                self.skip -= 1;
                continue;
            }

            match command {
                PaintCommand::PushClip {
                    transform: local,
                    clip,
                } => {
                    // Replay coordinates are physical pixels. Allow for
                    // snapped edges, hinting and antialiasing.
                    let bounds = (transform * *local)
                        .transform_rect_bbox(clip.bounding_box())
                        .inflate(3., 3.);
                    let outer = self.clips.last().copied().flatten();
                    self.clips
                        .push(Some(outer.map_or(bounds, |r| r.intersect(bounds))));
                }
                PaintCommand::PushLayer { .. } => self.clips.push(None),
                PaintCommand::PopLayer => {
                    self.clips.pop();
                }
                _ => {}
            }
            if let Some(output) = self.output.as_mut() {
                output.push(if transform == Affine::IDENTITY && motion == Vec2::ZERO {
                    command.clone()
                } else {
                    command
                        .clone()
                        .transformed_with_text_motion(transform, motion)
                });
            }
        }
        false
    }
}

fn retained_prefix(current: &Scene, previous: &Scene, limit: usize) -> usize {
    let mut count = 0;
    for (current, previous) in current.commands.iter().zip(previous.commands.iter()) {
        let available = limit - count;
        if available == 0 {
            break;
        }
        match (current, previous) {
            (
                PaintCommand::Fragment {
                    scene: a,
                    transform: ta,
                },
                PaintCommand::Fragment {
                    scene: b,
                    transform: tb,
                },
            ) if ta == tb => {
                let old = b.commands.expanded_size();
                let new = a.commands.expanded_size();
                let available = available.min(old.commands).min(new.commands);
                let equal = if a.shares_commands_with(b) {
                    available.min(old.leading_fills)
                } else {
                    retained_prefix(a, b, available)
                };
                count += equal;
                if equal != available || old.commands != new.commands {
                    break;
                }
            }
            (PaintCommand::Fill { .. }, PaintCommand::Fill { .. }) if current == previous => {
                count += 1
            }
            _ => break,
        }
    }
    count
}

fn expand_suffix(
    scene: &Scene,
    transform: Affine,
    inherited_motion: Vec2,
    skip: &mut usize,
    out: &mut Vec<PaintCommand>,
) {
    let motion = scene.accumulated_text_motion(transform, inherited_motion);
    for command in &scene.commands {
        match command {
            PaintCommand::Fragment {
                scene,
                transform: local,
            } => {
                if *skip > 0 {
                    let len = scene.commands.expanded_size().commands;
                    if len <= *skip {
                        *skip -= len;
                        continue;
                    }
                }
                expand_suffix(scene, transform * *local, motion, skip, out);
            }
            _ if *skip > 0 => *skip -= 1,
            command if transform == Affine::IDENTITY && motion == Vec2::ZERO => {
                out.push(command.clone())
            }
            command => out.push(
                command
                    .clone()
                    .transformed_with_text_motion(transform, motion),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use kurbo::Rect;
    use peniko::{Color, Fill};

    #[test]
    fn nested_ranges_survive_a_sibling_edit_but_not_a_parent_move() {
        let panel = |color| {
            let mut scene = Scene::new();
            for _ in 0..MIN_PROJECTED_COMMANDS {
                scene.draw_box_shadow(Affine::IDENTITY, Rect::new(2., 2., 8., 8.), color, 1., 2.);
            }
            scene
        };
        let first = panel(Color::BLACK);
        let last = panel(Color::WHITE);
        let frame = |x| {
            let mut group = Scene::new();
            for child in [
                first.clone(),
                panel(Color::from_rgb8(x, 0, 0)),
                last.clone(),
            ] {
                group.append_cached_scene(child, Affine::IDENTITY);
            }
            let mut root = Scene::new();
            root.append_cached_scene(group, Affine::scale(if x == 3 { 2. } else { 1.5 }));
            root
        };
        let mut root = frame(0);
        let mut previous = PreparedCommands::expand_for_replay(&root, None, true);
        for i in 1..=3 {
            let next = frame(i);
            let current = PreparedCommands::expand_for_replay(
                &next,
                Some((&root, &previous, 128..=128)),
                true,
            );
            let n = MIN_PROJECTED_COMMANDS;
            let ranges = current
                .shared_damage_projections(&previous)
                .collect::<Vec<_>>();
            if i == 2 {
                assert_eq!(ranges, [0..n, 2 * n..3 * n]);
            } else {
                assert!(ranges.is_empty());
            }
            assert!(current.same_commands(&PreparedCommands::from(&next.flattened())));
            root = next;
            previous = current;
        }
    }

    #[test]
    fn clip_rejection_matches_four_corners_even_with_reflection_or_rotation() {
        let ink = Rect::new(1., 2., 4., 5.);
        for transform in [
            Affine::translate((0.5, -1.)),
            Affine::scale_non_uniform(-1., 2.),
            Affine::scale(0.),
            Affine::rotate(0.7),
        ] {
            let bounds = transform.transform_rect_bbox(ink);
            for clip in [
                bounds,
                Rect::new(bounds.x1, -20., 20., 20.),
                Rect::new(-20., -20., 0., 20.),
                Rect::ZERO,
            ] {
                assert_eq!(
                    outside_clip(transform, ink, clip),
                    bounds.intersect(clip).is_zero_area()
                );
            }
        }
    }

    #[test]
    fn projected_span_tracks_placement_prefix_clip_and_content() {
        let rect = Rect::new(0., 0., 10., 10.);
        let mut panel = Scene::new();
        for _ in 0..128 {
            panel.draw_box_shadow(Affine::IDENTITY, rect, Color::BLACK, 1., 2.);
        }
        let frame = |panel: &Scene, x, prefix, clipped| {
            let mut scene = Scene::new();
            if prefix {
                scene.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &rect);
            }
            if clipped {
                scene.push_clip_layer(Affine::IDENTITY, &rect);
            }
            scene.append_cached_scene(panel.clone(), Affine::translate((x, 0.)));
            if clipped {
                scene.pop_layer();
            }
            scene
        };
        let mut source = frame(&panel, 10., false, false);
        let mut previous = PreparedCommands::expand_for_replay(&source, None, true);
        // Moving a fragment or changing its sibling index starts a
        // fresh projection. Only consecutive stable frames can reuse it.
        for (x, prefix, clipped, cached, reused) in [
            (10., false, false, true, false),
            (10., false, false, true, true),
            (20., false, false, true, false),
            (20., true, false, false, false),
            (20., true, false, true, false),
            (20., true, false, true, true),
            (20., false, true, false, false),
            (20., false, false, false, false),
            (20., false, false, true, false),
        ] {
            let next = frame(&panel, x, prefix, clipped);
            let projected = PreparedCommands::expand_for_replay(
                &next,
                Some((&source, &previous, 128..=128)),
                true,
            );
            assert_eq!(
                previous
                    .spans
                    .first()
                    .zip(projected.spans.first())
                    .is_some_and(|(a, b)| Arc::ptr_eq(a, b)),
                reused
            );
            let start = usize::from(prefix);
            assert_eq!(
                projected.shared_damage_projections(&previous).next(),
                reused.then_some(start..start + 128)
            );
            assert_eq!(
                !projected.spans.is_empty(),
                cached,
                "{x} prefix={prefix} clipped={clipped}"
            );
            assert!(
                projected.same_commands(&PreparedCommands::expand_for_replay(&next, None, true))
            );
            source = next;
            previous = projected;
        }
        panel.commands[0] = panel.commands[0]
            .clone()
            .transformed_with_text_motion(Affine::translate((5., 0.)), Vec2::ZERO);
        let next = frame(&panel, 20., false, false);
        let changed =
            PreparedCommands::expand_for_replay(&next, Some((&source, &previous, 128..=128)), true);
        assert!(changed.same_commands(&PreparedCommands::expand_for_replay(&next, None, true)));
        assert!(changed.spans.is_empty());
    }

    #[test]
    fn replay_preserves_only_balanced_identity_layer_bodies() {
        let clip = Rect::new(0., 0., 12., 12.);
        let mut balanced = Scene::new();
        balanced.push_layer(peniko::Compose::SrcOver, 0.7, Affine::IDENTITY, &clip, None);
        balanced.fill(Fill::NonZero, Affine::IDENTITY, Color::WHITE, None, &clip);
        balanced.pop_layer();
        let mut premature_close = Scene::new();
        premature_close.pop_layer();
        premature_close.push_clip_layer(Affine::IDENTITY, &clip);

        for (child, transform, retained) in [
            (&balanced, Affine::IDENTITY, true),
            (&balanced, Affine::translate((1., 0.)), false),
            (&premature_close, Affine::IDENTITY, false),
        ] {
            let mut root = Scene::new();
            root.push_layer(peniko::Compose::SrcOver, 0.5, Affine::IDENTITY, &clip, None);
            root.append_cached_scene(child.clone(), transform);
            root.pop_layer();
            let replay = PreparedCommands::expand_for_replay(&root, None, true);
            if retained {
                assert_eq!(replay.len(), 3);
                assert!(matches!(
                    replay.get(1),
                    Some(PaintCommand::Fragment { scene, .. }) if scene.shares_commands_with(child)
                ));
            } else {
                assert!(replay.same_commands(&PreparedCommands::expand(&root, None)));
            }
        }
    }

    #[test]
    fn retained_fills_share_the_expanded_buffer_without_hiding_changes() {
        let fill = |scene: &mut Scene, x| {
            scene.fill(
                Fill::NonZero,
                Affine::translate((x, 0.)),
                Color::WHITE,
                None,
                &Rect::new(0., 0., 4., 4.),
            );
        };
        let mut leaf = Scene::new();
        fill(&mut leaf, 4.);
        fill(&mut leaf, 8.);
        let mut shared = Scene::new();
        shared.append_cached_scene(leaf.clone(), Affine::scale(2.));
        shared.append_cached_scene(leaf.clone(), Affine::translate((20., 0.)));
        let frame = |shared: &Scene, offset| {
            let mut scene = Scene::new();
            fill(&mut scene, 0.);
            scene.append_cached_scene(shared.clone(), Affine::translate((12., 0.)));
            fill(&mut scene, offset);
            scene
        };

        let initial = frame(&shared, 28.);
        let previous = PreparedCommands::expand(&initial, None);
        let next = frame(&shared, 32.);
        let retained = PreparedCommands::expand(&next, Some((&initial, &previous, 2..=5)));
        assert_eq!(retained.shared_leading(&previous), 5);
        assert!(retained.same_commands(&PreparedCommands::expand(&next, None)));
        assert_eq!(retained.matching_fill_prefix(&previous, 5).count(), 5);

        // Change a copy of a scene whose expanded size was already cached.
        let mut edited = shared.clone();
        edited.commands.clear();
        edited.append_cached_scene(leaf, Affine::translate((30., 0.)));
        let changed = frame(&edited, 36.);
        let expanded = PreparedCommands::expand(&changed, Some((&next, &retained, 2..=5)));
        assert_eq!(expanded.shared_leading(&retained), 0);
        assert!(expanded.same_commands(&PreparedCommands::expand(&changed, None)));

        let mut longer = shared.clone();
        fill(&mut longer, 44.);
        let inserted = frame(&longer, 28.);
        let expanded = PreparedCommands::expand(&inserted, Some((&initial, &previous, 2..=6)));
        assert_eq!(expanded.shared_leading(&previous), 5);
        assert!(expanded.same_commands(&PreparedCommands::expand(&inserted, None)));
    }
}
