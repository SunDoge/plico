//! Optional redraw information, independent of layout and window APIs.
use crate::paint::prepared::{MatchingFillPrefix, PreparedCommands};
use kurbo::Rect;

mod clip_edit;
mod spatial;

/// Conservative locality contract shared by flattened commands and fragments.
/// Additive source pixels affect only their own coverage, like source-over.
pub(crate) fn layer_requires_full_damage(blend: peniko::BlendMode, filtered: bool) -> bool {
    filtered
        || blend.mix != peniko::Mix::Normal
        || !matches!(
            blend.compose,
            peniko::Compose::SrcOver | peniko::Compose::Plus | peniko::Compose::PlusLighter
        )
}

/// Damage in physical surface pixels, relative to the last successful draw.
/// Consumers may always promote a region to `Full`. Producers must include
/// both old and new ink bounds, including effects and overlapping content.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DamageRegion {
    /// Contents or preservation are unknown; replace the entire surface.
    #[default]
    Full,
    /// The previous surface contents remain valid without drawing.
    Empty,
    /// Redraw this rectangle (consumers round outwards to pixel boundaries).
    Rect(Rect),
}

impl DamageRegion {
    /// Whether two conservative regions overlap. Unknown/full bounds cannot
    /// be culled; an empty region never intersects anything.
    pub fn intersects(self, other: Self) -> bool {
        match (self, other) {
            (Self::Empty, _) | (_, Self::Empty) => false,
            (Self::Full, _) | (_, Self::Full) => true,
            (Self::Rect(a), Self::Rect(b)) => {
                let r = a.intersect(b);
                r.width() > 0. && r.height() > 0.
            }
        }
    }
    /// Fraction of a surface covered after clipping; zero for an empty surface.
    pub fn coverage(self, width: u32, height: u32) -> f64 {
        if width == 0 || height == 0 {
            return 0.;
        }
        match self.for_surface(width, height) {
            Self::Full => 1.,
            Self::Empty => 0.,
            Self::Rect(r) => r.area() / (f64::from(width) * f64::from(height)),
        }
    }
    /// Round outwards and intersect the surface. Invalid geometry falls back
    /// to full damage; a finite empty or offscreen rectangle becomes empty.
    pub fn for_surface(self, width: u32, height: u32) -> Self {
        match self {
            Self::Rect(r) => {
                if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) {
                    return Self::Full;
                }
                if r.x0 >= r.x1 || r.y0 >= r.y1 {
                    return Self::Empty;
                }
                let r = Rect::new(r.x0.floor(), r.y0.floor(), r.x1.ceil(), r.y1.ceil())
                    .intersect(Rect::new(0., 0., width as f64, height as f64));
                if r.width() <= 0. || r.height() <= 0. {
                    Self::Empty
                } else {
                    Self::Rect(r)
                }
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repair_scissors_clip_merge_and_preserve_empty_frames() {
        let stale = [[1, 2, 10, 10], [18, 0, u32::MAX, 4]];
        let change = [[7, 3, 7, 5], [0, 20, 4, 4]];
        let combined = DamageRects::merge_scissors([20, 20], &[&stale, &[], &change]);
        let mut scissors = combined.scissors().unwrap();
        scissors.sort_unstable();
        assert_eq!(scissors, [[1, 2, 13, 10], [18, 0, 2, 4]]);
        assert_eq!(DamageRects::default().scissors(), Some(vec![]));
    }

    #[test]
    fn sparse_rects_are_bounded_disjoint_and_cover_all_original_damage() {
        let mut regions = DamageRects {
            limit: 8,
            ..Default::default()
        };
        let originals: Vec<_> = (0..20)
            .map(|i| {
                Rect::new(
                    (i % 5) as f64 * 20.,
                    (i / 5) as f64 * 20.,
                    (i % 5) as f64 * 20. + 3.,
                    (i / 5) as f64 * 20. + 3.,
                )
            })
            .collect();
        for rect in &originals {
            regions.add(DamageRegion::Rect(*rect));
        }
        assert!(regions.rects().len() <= 8);
        for original in originals {
            assert!(regions.rects().iter().any(|r| r.union(original) == *r));
        }
        for (i, a) in regions.rects().iter().enumerate() {
            for b in &regions.rects()[i + 1..] {
                assert!(a.intersect(*b).area() == 0.);
            }
        }
        assert!(regions.coverage(100, 100) <= regions.bounding_region().coverage(100, 100));
        regions.add(DamageRegion::Full);
        assert!(regions.is_full());
        assert!(regions.scissors().is_none());
        assert_eq!(regions.coverage(100, 100), 1.);
    }
    #[test]
    fn normalization_rounds_outwards_clamps_and_rejects_nonfinite_geometry() {
        assert_eq!(
            DamageRegion::Rect(Rect::new(-2.2, 1.1, 8.1, 12.)).for_surface(10, 10),
            DamageRegion::Rect(Rect::new(0., 1., 9., 10.))
        );
        assert_eq!(
            DamageRegion::Rect(Rect::new(12., 0., 14., 1.)).for_surface(10, 10),
            DamageRegion::Empty
        );
        assert_eq!(
            DamageRegion::Rect(Rect::new(2., 0., 1., 1.)).for_surface(10, 10),
            DamageRegion::Empty
        );
        assert_eq!(
            DamageRegion::Rect(Rect::new(0., 0., f64::INFINITY, 1.)).for_surface(10, 10),
            DamageRegion::Full
        );
    }
}

/// A bounded, non-overlapping set of conservative physical-pixel damage rects.
/// Full damage has no finite rectangle list; use [`Self::is_full`] first.
#[derive(Debug)]
pub struct DamageRects {
    full: bool,
    rects: Vec<Rect>,
    limit: usize,
}
impl Default for DamageRects {
    fn default() -> Self {
        Self {
            full: false,
            rects: Vec::new(),
            limit: 1,
        }
    }
}
impl DamageRects {
    const MAX_RECTS: usize = 8;

    /// Combine physical `[x, y, width, height]` scissors from successive frames.
    /// Overlaps must only be drawn once, even for translucent content.
    pub fn merge_scissors(size: [u32; 2], frames: &[&[[u32; 4]]]) -> Self {
        let mut damage = Self {
            limit: Self::MAX_RECTS,
            ..Self::default()
        };
        for frame in frames {
            for &rect in *frame {
                let [x, y, w, h] = rect.map(f64::from);
                let region = DamageRegion::Rect(Rect::new(x, y, x + w, y + h));
                damage.add_with_merge(region.for_surface(size[0], size[1]), false);
            }
        }
        damage
    }

    /// Convert disjoint physical damage to GPU scissors. None requires a full draw.
    pub fn scissors(&self) -> Option<Vec<[u32; 4]>> {
        (!self.full).then(|| {
            self.rects
                .iter()
                .map(|r| {
                    [
                        r.x0 as u32,
                        r.y0 as u32,
                        r.width() as u32,
                        r.height() as u32,
                    ]
                })
                .collect()
        })
    }

    fn clear(&mut self) {
        self.full = false;
        self.rects.clear();
    }
    fn add(&mut self, region: DamageRegion) {
        self.add_with_merge(region, true);
    }
    fn add_with_merge(&mut self, region: DamageRegion, merge_touching: bool) {
        if self.full {
            return;
        }
        let mut rect = match region {
            DamageRegion::Empty => return,
            DamageRegion::Full => {
                self.full = true;
                self.rects.clear();
                return;
            }
            DamageRegion::Rect(rect) => rect,
        };
        if self.limit == 1 && !self.rects.is_empty() {
            self.rects[0] = self.rects[0].union(rect);
            return;
        }
        let mut i = 0;
        while i < self.rects.len() {
            let old = self.rects[i];
            let merge = if merge_touching {
                old.x0 <= rect.x1 && rect.x0 <= old.x1 && old.y0 <= rect.y1 && rect.y0 <= old.y1
            } else {
                !old.intersect(rect).is_zero_area()
            };
            if merge {
                rect = rect.union(self.rects.swap_remove(i));
                i = 0;
            } else {
                i += 1;
            }
        }
        self.rects.push(rect);
        if self.rects.len() > self.limit {
            let mut best = (0, 1, f64::INFINITY);
            for i in 0..self.rects.len() {
                for j in i + 1..self.rects.len() {
                    let cost = self.rects[i].union(self.rects[j]).area()
                        - self.rects[i].area()
                        - self.rects[j].area();
                    if cost < best.2 {
                        best = (i, j, cost);
                    }
                }
            }
            let b = self.rects.swap_remove(best.1);
            let a = self.rects.swap_remove(best.0);
            self.add_with_merge(DamageRegion::Rect(a.union(b)), merge_touching);
        }
    }
    /// Whether the complete target must be redrawn.
    pub fn is_full(&self) -> bool {
        self.full
    }
    /// Disjoint rectangles, rounded/clamped by the tracker to its target.
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }
    /// Conservative bounding damage, retaining the original single-rect API.
    pub fn bounding_region(&self) -> DamageRegion {
        if self.full {
            DamageRegion::Full
        } else {
            self.rects
                .iter()
                .copied()
                .map(DamageRegion::Rect)
                .fold(DamageRegion::Empty, DamageRegion::union)
        }
    }
    /// Target coverage after clipping. Rectangles are disjoint, so no overlap
    /// is double counted. This differs from the bounding rectangle's coverage.
    pub fn coverage(&self, width: u32, height: u32) -> f64 {
        if width == 0 || height == 0 {
            return 0.;
        }
        if self.full {
            return 1.;
        }
        let viewport = Rect::new(0., 0., width as f64, height as f64);
        self.rects
            .iter()
            .map(|r| r.intersect(viewport).area())
            .sum::<f64>()
            / viewport.area()
    }
}

/// Optional command-stream damage producer, independent of UI identity/layout.
///
/// Keep one tracker per preserved render target. `update` compares against that
/// target's previous commands, including removed commands and changed scopes.
/// The backend supplies conservative ink bounds for leaf commands; unknown
/// bounds use their enclosing clip, or full damage when there is no clip.
/// Call [`Self::invalidate`] after any failed draw/submission or content loss.
#[derive(Default)]
pub struct SceneDamageTracker {
    spatial: spatial::SpatialIndex,
    unchanged_backdrop_inputs: Vec<usize>,
    regions: DamageRects,
    previous: Option<PreparedCommands>,
    bounds: Vec<DamageRegion>,
    contexts: Vec<Option<Rect>>,
    old_bounds: Vec<DamageRegion>,
    old_contexts: Vec<Option<Rect>>,
    nonlocal: bool,
    isolated_gaussian_damage: bool,
    clip_strip_damage: bool,
    clip_regions: DamageRects,
    size: Option<(u32, u32)>,
}
impl DamageRegion {
    /// Conservative union; full damage dominates and empty damage is neutral.
    pub fn union(self, other: Self) -> Self {
        match (self, other) {
            (Self::Full, _) | (_, Self::Full) => Self::Full,
            (Self::Empty, r) | (r, Self::Empty) => r,
            (Self::Rect(a), Self::Rect(b)) => Self::Rect(a.union(b)),
        }
    }
}
fn same_damage_command(a: &crate::PaintCommand, b: &crate::PaintCommand) -> bool {
    use crate::PaintCommand;
    match (a, b) {
        (
            PaintCommand::Fragment {
                scene: a,
                transform: ta,
            },
            PaintCommand::Fragment {
                scene: b,
                transform: tb,
            },
        ) if ta == tb && a.shares_commands_with(b) => true,
        _ => a == b,
    }
}

/// One contiguous edit, bracketed by unchanged commands as in MyGO's Differ.
/// Use positional comparison when the command counts agree.
struct ShiftedCommands {
    prefix: usize,
    old_end: usize,
    current_end: usize,
}

impl ShiftedCommands {
    fn detect(
        previous: &PreparedCommands,
        current: &PreparedCommands,
        leading: usize,
    ) -> Option<Self> {
        let old_count = previous.len();
        let current_count = current.len();
        if old_count == current_count {
            return None;
        }
        let limit = old_count.min(current_count);
        let prefix = leading
            + previous
                .iter_from(leading)
                .zip(current.iter_from(leading))
                .take_while(|(a, b)| same_damage_command(a, b))
                .count();
        let suffix = (1..=limit - prefix)
            .take_while(|&offset| {
                same_damage_command(
                    previous.get(old_count - offset).unwrap(),
                    current.get(current_count - offset).unwrap(),
                )
            })
            .count();
        (suffix != 0).then_some(Self {
            prefix,
            old_end: old_count - suffix,
            current_end: current_count - suffix,
        })
    }

    fn old_index(&self, index: usize) -> Option<usize> {
        if index < self.prefix {
            Some(index)
        } else if index >= self.current_end {
            Some(self.old_end + (index - self.current_end))
        } else {
            None
        }
    }
}

impl SceneDamageTracker {
    /// Readers whose sampling rectangle does not intersect any change in
    /// their painter prefix. The backend must pass the exact captured extent
    /// before using this result to reuse a snapshot.
    pub fn unchanged_backdrop_inputs(&self) -> &[usize] {
        &self.unchanged_backdrop_inputs
    }
    /// Opt into up to eight disjoint rectangles; otherwise accumulate one bounding rect.
    pub fn set_multi_rect_damage(&mut self, enabled: bool) {
        self.regions.limit = if enabled { DamageRects::MAX_RECTS } else { 1 };
    }
    /// Allow a Gaussian-filtered group to invalidate its complete output clip.
    /// The backend must rerasterize the entire isolated source and its halo
    /// before replaying any part of its composited output.
    pub fn set_isolated_gaussian_damage(&mut self, enabled: bool) {
        if self.isolated_gaussian_damage != enabled {
            self.invalidate();
            self.isolated_gaussian_damage = enabled;
        }
    }
    /// Damage rectangles from the most recent update.
    pub fn damage_rects(&self) -> &DamageRects {
        &self.regions
    }
    /// Conservative bounds of a command from the last [`Self::update`].
    /// Consumers must use the exact command stream passed to that update.
    /// Missing entries remain unknown and must not be culled.
    pub fn command_bounds(&self, index: usize) -> DamageRegion {
        self.bounds
            .get(index)
            .copied()
            .unwrap_or(DamageRegion::Full)
    }
    /// Forget target contents; the next update reports full damage.
    pub fn invalidate(&mut self) {
        self.previous = None;
        self.regions.clear();
        self.unchanged_backdrop_inputs.clear();
        self.regions.add(DamageRegion::Full);
        self.bounds.clear();
        self.contexts.clear();
        self.nonlocal = false;
        self.size = None;
    }

    /// Enable strip damage if rectangular clips only affect final coverage of
    /// ordinary fills and SVGs, without changing their underlying raster.
    #[doc(hidden)]
    pub fn set_clip_strip_damage(&mut self, enabled: bool) {
        self.clip_strip_damage = enabled;
    }

    /// Read-only check against the retained target's validated history.
    /// Nonlocal effects stay conservative. As with `update`, the owner must
    /// invalidate history after content/resource loss or a failed submission.
    pub fn matches_retained_scene(&self, scene: &crate::Scene, width: u32, height: u32) -> bool {
        self.matches_prepared_commands(&PreparedCommands::from(scene), width, height)
    }

    #[doc(hidden)]
    pub fn matches_prepared_commands(
        &self,
        commands: &PreparedCommands,
        width: u32,
        height: u32,
    ) -> bool {
        !self.nonlocal
            && self.size == Some((width, height))
            && self
                .previous
                .as_ref()
                .is_some_and(|previous| commands.same_commands(previous))
    }

    /// Record an unchanged frame without replaying its commands. The exact
    /// command stream has the same retained bounds. Refresh the snapshot
    /// identity so later updates can still match a shared prefix.
    #[doc(hidden)]
    pub fn retain_unchanged_prepared(
        &mut self,
        commands: &PreparedCommands,
        [width, height]: [u32; 2],
    ) -> bool {
        if !self.matches_prepared_commands(commands, width, height) {
            return false;
        }
        self.previous = Some(commands.clone());
        self.regions.clear();
        self.unchanged_backdrop_inputs.clear();
        true
    }

    /// Estimate conservative damage from the target's last command stream.
    /// `ink` returns physical-pixel ink bounds *after* the command transform.
    /// Return `None` for unknown bounds. The tracker adds a one-pixel guard
    /// around bounds for raster edge coverage and intersects enclosing clips.
    /// Filters force full damage. ShaderEffect surfaces have sealed uniform-only
    /// inputs (including time) and a bounded output; an ink consumer can provide
    /// that output rectangle. Unknown bounds still fall back conservatively.
    pub fn update(
        &mut self,
        scene: &crate::Scene,
        width: u32,
        height: u32,
        mut ink: impl FnMut(&crate::PaintCommand) -> Option<Rect>,
    ) -> DamageRegion {
        self.update_indexed(scene, width, height, |_, command| ink(command))
    }

    /// Like [`Self::update`], with the command index for consumers retaining
    /// native ink bounds alongside a prepared command stream.
    pub fn update_indexed(
        &mut self,
        scene: &crate::Scene,
        width: u32,
        height: u32,
        ink: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
    ) -> DamageRegion {
        self.update_indexed_with_backdrops(scene, width, height, ink, |_, _| None)
    }

    /// Opt into bounded backdrop dependencies. `backdrop_input` must return the
    /// complete physical-pixel region copied by the host before a backdrop draw,
    /// without intersecting the effect's output clip. Returning None keeps the
    /// conservative full-damage policy. The host must restore/replay all returned
    /// damage before sampling: old composited pixels are not a valid backdrop.
    /// Foreground changes are not propagated backwards as content changes, but
    /// replay expands to whole input/output regions of intersecting effects.
    pub fn update_indexed_with_backdrops(
        &mut self,
        scene: &crate::Scene,
        width: u32,
        height: u32,
        ink: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
        backdrop_input: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
    ) -> DamageRegion {
        self.update_indexed_with_backdrop_groups(
            scene,
            [width, height],
            ink,
            backdrop_input,
            |_| None,
        )
    }

    /// Also track isolated groups whose backend rerasterizes the whole source
    /// and composites it over a freshly replayed parent prefix. Group bounds
    /// are keyed by the opening command and contain (input, output).
    pub fn update_indexed_with_backdrop_groups(
        &mut self,
        scene: &crate::Scene,
        size: [u32; 2],
        ink: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
        backdrop_input: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
        mut backdrop_group: impl FnMut(usize) -> Option<(Rect, Rect)>,
    ) -> DamageRegion {
        self.update_with_fill_prefix(
            &PreparedCommands::from(scene),
            size,
            None,
            ink,
            backdrop_input,
            |index| backdrop_group(index).map(|(input, output)| (Some(input), output)),
            |_| Vec::new(),
        )
    }

    /// A verified prefix may reuse the prior bounds of root fills. Only pass
    /// it when the backend also reuses the same prepared geometry and ink.
    /// A prepared isolated layer can supply its output ink and optional
    /// backdrop input. Its source is rerasterized before compositing.
    /// The retained backdrop callback returns sorted shader command indices
    /// whose unchanged inputs are already available independently of replay.
    /// The host must clip those shaders to the damage rectangles.
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn update_with_fill_prefix(
        &mut self,
        commands: &PreparedCommands,
        [width, height]: [u32; 2],
        prefix: Option<&MatchingFillPrefix>,
        mut ink: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
        mut backdrop_input: impl FnMut(usize, &crate::PaintCommand) -> Option<Rect>,
        mut isolated_layer: impl FnMut(usize) -> Option<(Option<Rect>, Rect)>,
        retained_backdrops: impl FnOnce(&[usize]) -> Vec<usize>,
    ) -> DamageRegion {
        use crate::PaintCommand;
        use kurbo::Shape;
        self.regions.clear();
        self.unchanged_backdrop_inputs.clear();
        if self.previous.is_none() || self.size != Some((width, height)) || self.nonlocal {
            self.regions.add(DamageRegion::Full);
        }
        let unchanged_fills = prefix
            .filter(|prefix| {
                !self.regions.is_full()
                    && self
                        .previous
                        .as_ref()
                        .is_some_and(|old| prefix.matches(old, commands))
            })
            .map_or(0, |prefix| prefix.count());
        let shifted = self
            .previous
            .as_ref()
            .filter(|_| !self.regions.is_full())
            .and_then(|old| ShiftedCommands::detect(old, commands, unchanged_fills));
        let mut clip_edit = (self.clip_strip_damage
            && !self.regions.is_full()
            && self
                .previous
                .as_ref()
                .is_some_and(|old| old.len() == commands.len()))
        .then(clip_edit::ClipEdit::default);
        if shifted.is_some() {
            // A new suffix index may overlap a still-live old index.
            // Reuse scratch buffers to keep those old bounds readable.
            std::mem::swap(&mut self.bounds, &mut self.old_bounds);
            std::mem::swap(&mut self.contexts, &mut self.old_contexts);
            self.bounds.clear();
            self.contexts.clear();
            self.bounds
                .extend_from_slice(&self.old_bounds[..unchanged_fills]);
            self.contexts
                .extend_from_slice(&self.old_contexts[..unchanged_fills]);
        }
        self.nonlocal = false;
        let trace = tracing::enabled!(target: "plico::perf::damage", tracing::Level::TRACE);
        let coverage = |regions: &DamageRects| regions.coverage(width, height);
        let mut changed_coverage = 0.;
        let mut forward_coverage = 0.;
        let mut atomic_coverage = 0.;
        let mut replay_coverage = 0.;
        let mut largest_change = (0., 0, "");
        let mut dependencies = Vec::new();
        let mut clips = Vec::new();
        let mut clip: Option<Rect> = None;
        let mut previous_prepared_layer = false;
        // Projection identity includes placement and the command range. Only
        // balanced, independent root spans can share bounds and clip contexts.
        let mut shared = self
            .previous
            .as_ref()
            .filter(|_| shifted.is_none() && clip_edit.is_none() && !self.regions.is_full())
            .into_iter()
            .flat_map(|old| commands.shared_damage_projections(old))
            .peekable();
        // A deletion may not leave any changed command in the current stream.
        // Only reuse covers in the matched suffix, never the unchanged prefix.
        let mut stable_suffix = match &shifted {
            Some(edit) => edit.current_end,
            None if self
                .previous
                .as_ref()
                .is_some_and(|old| old.len() == commands.len()) =>
            {
                0
            }
            None => commands.len(),
        };
        let mut changes = 0;
        let mut pending = commands.iter_from(unchanged_fills).enumerate();
        while let Some((offset, command)) = pending.next() {
            let index = offset + unchanged_fills;
            // The strip proof must still see every clip. Skip a whole range
            // only at its root, never while a nested clip is on the stack.
            if let Some(shared) = shared.next_if(|range| range.start == index) {
                if shared.len() > 1 {
                    pending.nth(shared.len() - 2);
                }
                continue;
            }
            if let Some(edit) = &shifted
                && index == edit.prefix
                && edit.old_end > edit.prefix
            {
                // The old pixels are already invalid by the time a reader
                // after the shared prefix samples the target. Marking the edit
                // here also invalidates any already-open isolated layer.
                let before = trace.then(|| coverage(&self.regions));
                for &bounds in &self.old_bounds[edit.prefix..edit.old_end] {
                    self.regions.add(bounds);
                }
                changes += 1;
                if let Some(before) = before {
                    changed_coverage += coverage(&self.regions) - before;
                }
            }
            let (old_index, previous_bounds, previous_contexts) = if let Some(edit) = &shifted {
                (edit.old_index(index), &self.old_bounds, &self.old_contexts)
            } else {
                (Some(index), &self.bounds, &self.contexts)
            };
            let old_bounds = old_index
                .and_then(|index| previous_bounds.get(index))
                .copied();
            let old_context = old_index
                .and_then(|index| previous_contexts.get(index))
                .copied();
            let context = clip;
            let group = if matches!(command, PaintCommand::PushLayer { .. }) {
                isolated_layer(index)
            } else {
                None
            };
            let follows_prepared_layer =
                std::mem::replace(&mut previous_prepared_layer, group.is_some());
            let input = group
                .and_then(|(input, _)| input)
                .or_else(|| match command {
                    PaintCommand::Shader { effect, .. } if effect.reads_backdrop() => {
                        backdrop_input(index, command)
                    }
                    _ => None,
                })
                .filter(|r| finite(*r))
                .map(|r| DamageRegion::Rect(r.inflate(1., 1.)).for_surface(width, height));
            let old_command = old_index.and_then(|index| self.previous.as_ref()?.get(index));
            let same_command = old_command.is_some_and(|old| same_damage_command(old, command));
            if let Some(edit) = &mut clip_edit
                && !edit.observe(command, old_command.filter(|_| !same_command))
            {
                clip_edit = None;
            }
            let bounds = match command {
                PaintCommand::PushLayer {
                    transform,
                    clip: path,
                    filter,
                    blend,
                    ..
                } => {
                    let isolated_gaussian = self.isolated_gaussian_damage
                        && filter.is_some_and(crate::filter::GaussianBlur::is_valid);
                    if layer_requires_full_damage(*blend, filter.is_some() && !isolated_gaussian) {
                        self.regions.add(DamageRegion::Full);
                        self.nonlocal = true;
                    }
                    let layer_clip = path.as_ref().map_or(clip, |path| {
                        let r = transform.transform_rect_bbox(path.bounding_box());
                        Some(clip.map_or(r, |outer| outer.intersect(r)))
                    });
                    let bounds = group.map_or_else(
                        || clip_region(layer_clip),
                        |(_, output)| {
                            if output.width() <= 0. || output.height() <= 0. {
                                DamageRegion::Empty
                            } else {
                                DamageRegion::Rect(output.inflate(1., 1.))
                            }
                        },
                    );
                    let atomic =
                        (isolated_gaussian || group.is_some()).then_some((changes, bounds));
                    clips.push((clip, atomic));
                    clip = group.map_or(layer_clip, |(_, output)| {
                        Some(layer_clip.map_or(output, |bounds| output.intersect(bounds)))
                    });
                    bounds
                }
                PaintCommand::PushClip {
                    transform,
                    clip: path,
                } => {
                    clips.push((clip, None));
                    let r = transform.transform_rect_bbox(path.bounding_box());
                    clip = Some(clip.map_or(r, |outer| outer.intersect(r)));
                    clip_region(clip)
                }
                PaintCommand::PopLayer => {
                    let mut bounds = clip_region(clip);
                    match clips.pop() {
                        Some((parent, atomic)) => {
                            if let Some((start, output)) = atomic {
                                bounds = output;
                                if changes != start {
                                    self.regions.add(output.for_surface(width, height));
                                }
                            }
                            clip = parent;
                        }
                        None => self.regions.add(DamageRegion::Full),
                    }
                    bounds
                }
                // A retained body inside a prepared atomic layer contributes
                // its version to the diff. The outer layer already contributes
                // the complete output ink and any input from the parent.
                PaintCommand::Fragment { .. }
                    if follows_prepared_layer
                        && matches!(commands.get(index + 1), Some(PaintCommand::PopLayer)) =>
                {
                    DamageRegion::Empty
                }
                PaintCommand::Fragment { scene, .. }
                    if !scene.is_local_replay_run() && scene.has_nonlocal_effects() =>
                {
                    self.nonlocal = true;
                    self.regions.add(DamageRegion::Full);
                    DamageRegion::Full
                }
                // Unbounded readers retain the legacy conservative policy.
                PaintCommand::Shader { effect, .. }
                    if effect.reads_backdrop() && input.is_none() =>
                {
                    self.nonlocal = true;
                    self.regions.add(DamageRegion::Full);
                    DamageRegion::Full
                }
                _ if same_command
                    && self.size == Some((width, height))
                    && old_context == Some(context) =>
                {
                    old_bounds.expect("matched command bounds")
                }
                _ => match ink(index, command) {
                    Some(r) if finite(r) => {
                        let r = r.inflate(1., 1.);
                        clip_region(Some(clip.map_or(r, |outer| r.intersect(outer))))
                    }
                    Some(_) => DamageRegion::Full,
                    None => clip_region(clip),
                },
            }
            .for_surface(width, height);
            let prefix_changed = input.is_some_and(|input| {
                self.regions.is_full()
                    || self
                        .regions
                        .rects()
                        .iter()
                        .any(|r| input.intersects(DamageRegion::Rect(*r)))
            });
            if input.is_some() && !prefix_changed {
                self.unchanged_backdrop_inputs.push(index);
            }
            let changed = !same_command || old_bounds != Some(bounds);
            if changed {
                stable_suffix = stable_suffix.max(index + 1);
                let before = trace.then(|| coverage(&self.regions));
                changes += 1;
                self.regions.add(bounds);
                if let Some(old) = old_bounds {
                    self.regions.add(old);
                }
                if let Some(before) = before {
                    let growth = coverage(&self.regions) - before;
                    changed_coverage += growth;
                    if growth > largest_change.0 {
                        let kind = match command {
                            PaintCommand::PushClip { .. } => "push_clip",
                            PaintCommand::PushLayer { .. } => "push_layer",
                            PaintCommand::PopLayer => "pop_layer",
                            PaintCommand::Fragment { .. } => "fragment",
                            PaintCommand::Shader { .. } => "shader",
                            PaintCommand::Paragraph { .. }
                            | PaintCommand::MovingParagraph { .. } => "paragraph",
                            PaintCommand::Fill { .. } => "fill",
                            _ => "other",
                        };
                        largest_change = (growth, index, kind);
                    }
                }
            }
            if let Some(input) = input {
                // Only the painter prefix can change this effect's input.
                // Marking its output now forwards changes to subsequent readers.
                if prefix_changed {
                    let before = trace.then(|| coverage(&self.regions));
                    self.regions.add(bounds);
                    if let Some(before) = before {
                        forward_coverage += coverage(&self.regions) - before;
                    }
                }
                dependencies.push((index, input, bounds));
            }
            if index < self.bounds.len() {
                self.contexts[index] = context;
                self.bounds[index] = bounds;
            } else {
                self.bounds.push(bounds);
                self.contexts.push(context);
            }
        }
        drop(shared);
        if shifted.is_none() {
            for removed in &self.bounds[commands.len()..] {
                self.regions.add(*removed);
            }
        }
        self.bounds.truncate(commands.len());
        self.contexts.truncate(commands.len());
        if !clips.is_empty() {
            self.regions.add(DamageRegion::Full);
        }
        let mut clip_strip = false;
        if let Some(edit) = clip_edit.filter(|_| !self.regions.is_full()) {
            self.clip_regions.clear();
            self.clip_regions.limit = self.regions.limit;
            edit.add_damage(width, height, &mut self.clip_regions);
            if !self.clip_regions.rects().is_empty()
                && coverage(&self.clip_regions) < coverage(&self.regions)
            {
                std::mem::swap(&mut self.regions, &mut self.clip_regions);
                clip_strip = true;
            }
        }
        // Readers may sample changed pixels before a later cover obscures them.
        if !dependencies.is_empty() || clip_strip {
            stable_suffix = commands.len();
        }
        self.spatial.build(
            commands,
            &self.bounds,
            unchanged_fills,
            stable_suffix,
            &mut self.regions,
        );
        let retained = retained_backdrops(&self.unchanged_backdrop_inputs);
        if !retained.is_empty() {
            dependencies.retain(|&(index, _, _)| retained.binary_search(&index).is_err());
        }
        // Restoring a dirty output can replay an otherwise unchanged reader.
        // Its entire input must be clean at that point in painter order. Repeat
        // with atomic text/stroke expansion until coverage reaches a fixed point;
        // this also handles chains of overlapping panes and rectangle coalescing.
        loop {
            if self.regions.is_full() {
                break;
            }
            let before = self.regions.coverage(width, height);
            self.spatial.expand(&mut self.regions);
            let after_atomic = trace.then(|| coverage(&self.regions));
            if let Some(after_atomic) = after_atomic {
                atomic_coverage += after_atomic - before;
            }
            for &(_, input, output) in &dependencies {
                if self.regions.is_full() {
                    break;
                }
                if self
                    .regions
                    .rects()
                    .iter()
                    .any(|r| output.intersects(DamageRegion::Rect(*r)))
                {
                    self.regions.add(input);
                    self.regions.add(output);
                }
            }
            let after_replay = coverage(&self.regions);
            if let Some(after_atomic) = after_atomic {
                replay_coverage += after_replay - after_atomic;
            }
            if self.regions.is_full() || after_replay == before {
                break;
            }
        }
        if trace {
            let old_count = self.previous.as_ref().map_or(0, PreparedCommands::len);
            let current_count = commands.len();
            let shifted_suffix = shifted
                .as_ref()
                .map_or(0, |edit| current_count - edit.current_end);
            tracing::trace!(
                target: "plico::perf::damage",
                old_count,
                current_count,
                changed_count = changes,
                shifted_suffix,
                changed_coverage,
                forward_coverage,
                atomic_coverage,
                replay_coverage,
                largest_change_coverage = largest_change.0,
                largest_change_index = largest_change.1,
                largest_change_kind = largest_change.2,
                clip_strip,
                "scene damage growth"
            );
        }
        self.previous = Some(commands.clone());
        self.size = Some((width, height));
        self.regions.bounding_region().for_surface(width, height)
    }
}
fn finite(r: Rect) -> bool {
    [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite())
}
fn clip_region(clip: Option<Rect>) -> DamageRegion {
    match clip {
        Some(r) if !finite(r) => DamageRegion::Full,
        Some(r) if r.width() <= 0. || r.height() <= 0. => DamageRegion::Empty,
        Some(r) => DamageRegion::Rect(r.inflate(1., 1.)),
        None => DamageRegion::Full,
    }
}

#[cfg(test)]
mod tracker_tests {
    use super::*;
    use crate::{PaintCommand, Scene};
    use kurbo::{Affine, Shape};
    use peniko::Color;
    fn bounds(command: &PaintCommand) -> Option<Rect> {
        match command {
            PaintCommand::Fill {
                shape, transform, ..
            } => Some(transform.transform_rect_bbox(shape.bounding_box())),
            _ => None,
        }
    }
    fn scene(x: f64) -> Scene {
        let mut s = Scene::new();
        s.fill_transformed(
            Affine::translate((x, 0.)),
            Color::BLACK,
            &Rect::new(0., 10., 10., 20.),
        );
        s
    }
    #[test]
    fn retained_probe_preserves_history_and_rejects_content_loss_or_size_changes() {
        let mut tracker = SceneDamageTracker::default();
        let baseline = scene(10.);
        assert!(!tracker.matches_retained_scene(&baseline, 100, 100));
        tracker.update(&baseline, 100, 100, bounds);
        assert!(tracker.matches_retained_scene(&baseline, 100, 100));
        assert!(!tracker.matches_retained_scene(&baseline, 200, 100));
        assert!(!tracker.matches_retained_scene(&scene(40.), 100, 100));
        assert!(tracker.matches_retained_scene(&baseline, 100, 100));
        assert_ne!(
            tracker.update(&scene(40.), 100, 100, bounds),
            DamageRegion::Empty
        );
        tracker.invalidate();
        assert!(!tracker.matches_retained_scene(&scene(40.), 100, 100));
    }
    #[test]
    fn tracks_old_new_removed_bounds_and_reuses_unchanged_ink() {
        let mut tracker = SceneDamageTracker::default();
        assert_eq!(
            tracker.update(&scene(10.), 100, 100, bounds),
            DamageRegion::Full
        );
        assert_eq!(
            tracker.update(&scene(10.), 100, 100, |_| panic!(
                "unchanged ink must be cached"
            )),
            DamageRegion::Empty
        );
        let DamageRegion::Rect(r) = tracker.update(&scene(40.), 100, 100, bounds) else {
            panic!()
        };
        assert!(r.x0 <= 10. && r.x1 >= 50.);
        let DamageRegion::Rect(r) = tracker.update(&Scene::new(), 100, 100, bounds) else {
            panic!()
        };
        assert!(r.x0 <= 40. && r.x1 >= 50.);
        tracker.invalidate();
        assert_eq!(
            tracker.update(&Scene::new(), 100, 100, bounds),
            DamageRegion::Full
        );
    }
    #[test]
    fn additive_layers_and_fragments_are_local_but_other_blends_remain_conservative() {
        for compose in [peniko::Compose::Plus, peniko::Compose::PlusLighter] {
            let make = |x| {
                let mut layer = Scene::new();
                layer.push_layer(
                    compose,
                    0.5,
                    Affine::IDENTITY,
                    &Rect::new(0., 0., 40., 40.),
                    None,
                );
                layer.append_scene(scene(x), Affine::IDENTITY);
                layer.pop_layer();
                layer
            };
            let mut tracker = SceneDamageTracker::default();
            let first = make(10.);
            assert!(!first.has_nonlocal_effects());
            assert_eq!(tracker.update(&first, 100, 100, bounds), DamageRegion::Full);
            assert_eq!(
                tracker.update(&first, 100, 100, bounds),
                DamageRegion::Empty
            );
            assert!(matches!(
                tracker.update(&make(12.), 100, 100, bounds),
                DamageRegion::Rect(_)
            ));
            let mut fragment = Scene::new();
            fragment.append_cached_scene(first, Affine::IDENTITY);
            assert!(!fragment.has_nonlocal_effects());
        }
        let mut multiply = Scene::new();
        multiply.push_layer(
            peniko::Mix::Multiply,
            1.,
            Affine::IDENTITY,
            &Rect::new(0., 0., 40., 40.),
            None,
        );
        multiply.pop_layer();
        assert!(multiply.has_nonlocal_effects());
        let mut tracker = SceneDamageTracker::default();
        for _ in 0..2 {
            assert_eq!(
                tracker.update(&multiply, 100, 100, bounds),
                DamageRegion::Full
            );
        }
    }

    #[test]
    fn resized_and_filtered_frames_invalidate_including_filter_removal() {
        let mut tracker = SceneDamageTracker::default();
        let mut s = scene(10.);
        s.push_layer(
            peniko::BlendMode::default(),
            1.,
            Affine::IDENTITY,
            &Rect::new(10., 10., 20., 20.),
            Some(crate::filter::GaussianBlur {
                sigma: 1.,
                edge: crate::filter::BlurEdge::Transparent,
            }),
        );
        s.pop_layer();
        assert_eq!(tracker.update(&s, 100, 100, bounds), DamageRegion::Full);
        assert_eq!(
            tracker.update(&scene(10.), 100, 100, bounds),
            DamageRegion::Full
        );
        assert_eq!(
            tracker.update(&scene(10.), 200, 100, bounds),
            DamageRegion::Full
        );
    }
    #[test]
    fn nested_nonlocal_effects_invalidate_unchanged_frames_and_removal() {
        let mut filtered = Scene::new();
        filtered.push_layer(
            peniko::BlendMode::default(),
            1.,
            Affine::IDENTITY,
            &Rect::new(0., 0., 10., 10.),
            Some(crate::filter::GaussianBlur {
                sigma: 1.,
                edge: crate::filter::BlurEdge::Transparent,
            }),
        );
        filtered.pop_layer();
        let mut inner = Scene::new();
        inner.append_cached_scene(filtered, Affine::IDENTITY);
        let mut outer = Scene::new();
        outer.append_cached_scene(inner, Affine::IDENTITY);
        assert!(outer.has_nonlocal_effects());
        let mut tracker = SceneDamageTracker::default();
        for _ in 0..3 {
            assert_eq!(
                tracker.update(&outer, 100, 100, |_| Some(Rect::new(0., 0., 10., 10.))),
                DamageRegion::Full
            );
            assert!(!tracker.matches_retained_scene(&outer, 100, 100));
        }
        let empty = Scene::new();
        assert!(!empty.has_nonlocal_effects());
        assert_eq!(tracker.update(&empty, 100, 100, bounds), DamageRegion::Full);
        assert_eq!(
            tracker.update(&empty, 100, 100, bounds),
            DamageRegion::Empty
        );
    }

    #[test]
    fn aa_commands_expand_partial_intersections_but_plain_fills_do_not() {
        let paragraph = PaintCommand::Paragraph {
            request: std::sync::Arc::new(
                crate::paragraph::request_from_paint(
                    &crate::style::Paint {
                        text: Some("AA text".into()),
                        ..Default::default()
                    },
                    None,
                )
                .unwrap(),
            ),
            transform: Affine::IDENTITY,
        };
        let mut stroked = Scene::new();
        stroked.stroke_shape(
            &kurbo::Stroke::new(2.),
            Color::BLACK,
            &Rect::new(0., 0., 60., 60.),
        );
        let stroke = stroked.commands[0].clone();
        let fill = scene(0.).commands[0].clone();
        for (command, atomic) in [(paragraph, true), (stroke, true), (fill, false)] {
            let mut source = Scene::new();
            source.commands.push(command);
            let mut spatial = spatial::SpatialIndex::default();
            let ink = DamageRegion::Rect(Rect::new(0., 0., 60., 60.));
            let damage = DamageRegion::Rect(Rect::new(10., 10., 20., 20.));
            let mut regions = DamageRects::default();
            regions.add(damage);
            spatial.build(&PreparedCommands::from(&source), &[ink], 0, 1, &mut regions);
            spatial.expand(&mut regions);
            assert_eq!(regions.bounding_region(), if atomic { ink } else { damage });
        }
    }

    #[test]
    fn unchanged_cover_hides_movement_and_deletion_until_revealed() {
        let covered = |x: Option<f64>| {
            let mut frame = x.map_or_else(Scene::new, scene);
            frame.fill_shape(Color::WHITE, &Rect::new(0., 0., 60., 60.));
            frame
        };
        let mut tracker = SceneDamageTracker::default();
        let mut update = |frame: Scene| tracker.update(&frame, 100, 100, bounds);
        assert_eq!(update(covered(Some(5.))), DamageRegion::Full);
        assert_eq!(update(covered(Some(20.))), DamageRegion::Empty);
        assert_eq!(update(covered(None)), DamageRegion::Empty);
        assert_eq!(update(covered(Some(30.))), DamageRegion::Empty);
        assert_ne!(update(scene(30.)), DamageRegion::Empty);
    }

    #[test]
    fn occlusion_discards_only_covered_scissors_across_blocks() {
        let frame = |x| {
            let mut frame = scene(x);
            frame.fill_shape(Color::BLACK, &Rect::new(x + 100., 10., x + 110., 20.));
            for i in 0..34 {
                let left = 200. + (i * 5) as f64;
                frame.fill_shape(Color::WHITE, &Rect::new(left, 0., left + 4., 4.));
            }
            frame.fill_shape(Color::WHITE, &Rect::new(0., 0., 60., 60.));
            frame
        };
        let mut tracker = SceneDamageTracker::default();
        tracker.set_multi_rect_damage(true);
        tracker.update(&frame(5.), 400, 100, bounds);
        let dirty = tracker.update(&frame(6.), 400, 100, bounds);
        let mut exposed = SceneDamageTracker::default();
        exposed.update(&scene(105.), 400, 100, bounds);
        assert_eq!(dirty, exposed.update(&scene(106.), 400, 100, bounds));
    }

    #[test]
    fn keep_exposed_edges_and_nonopaque_or_clipped_changes() {
        for mode in 0..5 {
            let frame = |x| {
                let mut frame = scene(x);
                let r = Rect::new(0., 0., 60., 60.);
                match mode {
                    0 => frame.fill_shape(Color::from_rgba8(255, 255, 255, 254), &r),
                    1 => {
                        frame.push_clip(&Rect::new(0., 0., 4., 4.));
                        frame.fill_shape(Color::WHITE, &r);
                        frame.pop_layer();
                    }
                    2 => {
                        frame.push_opacity_layer(0.5);
                        frame.fill_shape(Color::WHITE, &r);
                        frame.pop_layer();
                    }
                    3 => frame.fill_shape(Color::WHITE, &Rect::new(4., 0., 60., 60.)),
                    _ => {
                        frame.fill_shape(Color::WHITE, &r);
                        frame.fill_shape(Color::BLACK, &Rect::new(x, 10., x + 10., 20.));
                    }
                }
                frame
            };
            let mut t = SceneDamageTracker::default();
            t.update(&frame(5.), 100, 100, bounds);
            assert_ne!(
                t.update(&frame(10.), 100, 100, bounds),
                DamageRegion::Empty,
                "mode {mode}"
            );
        }
    }

    #[test]
    fn root_fill_prefix_is_used_only_with_its_exact_damage_history() {
        let frame = |root, moving| {
            let mut result = scene(root);
            result.append_scene(scene(moving), Affine::IDENTITY);
            result
        };
        let first = frame(0., 20.);
        let next = frame(0., 24.);
        let unrelated = frame(60., 20.);
        let prepared = PreparedCommands::from(&next);
        let prefix = prepared.matching_fill_prefix(&PreparedCommands::from(&first), 2);
        assert_eq!(prefix.count(), 1);
        for starting in [&first, &unrelated] {
            let mut ordinary = SceneDamageTracker::default();
            let mut shared = SceneDamageTracker::default();
            ordinary.update(starting, 100, 100, bounds);
            shared.update(starting, 100, 100, bounds);
            assert_eq!(
                shared.update_with_fill_prefix(
                    &prepared,
                    [100, 100],
                    Some(&prefix),
                    |_, command| bounds(command),
                    |_, _| None,
                    |_| None,
                    |_| Vec::new(),
                ),
                ordinary.update(&next, 100, 100, bounds),
            );
            assert_eq!(shared.command_bounds(0), ordinary.command_bounds(0));
        }
    }

    #[test]
    fn projected_panel_preserves_clip_bounds_and_damage_after_the_panel() {
        let mut panel = Scene::new();
        let rect = Rect::new(0., 0., 20., 20.);
        panel.push_clip(&rect);
        for _ in 0..128 {
            panel.draw_box_shadow(Affine::IDENTITY, rect, Color::BLACK, 1., 2.);
        }
        panel.pop_layer();
        let frame = |x| {
            let mut root = Scene::new();
            root.append_cached_scene(panel.clone(), Affine::translate((12., 6.)));
            root.append_scene(scene(x), Affine::IDENTITY);
            root
        };
        let mut tracker = SceneDamageTracker::default();
        let mut oracle = SceneDamageTracker::default();
        let mut old = frame(50.);
        let mut previous = PreparedCommands::expand_for_replay(&old, None, true);
        for (x, width) in [(50., 100), (60., 100), (60., 80), (55., 80)] {
            let next = frame(x);
            let current = PreparedCommands::expand_for_replay(
                &next,
                Some((&old, &previous, 128..=128)),
                true,
            );
            if x != 50. {
                assert_eq!(
                    current.shared_damage_projections(&previous).next(),
                    Some(0..130)
                );
            }
            let damage = tracker.update_with_fill_prefix(
                &current,
                [width, 100],
                None,
                |_, command| bounds(command),
                |_, _| None,
                |_| None,
                |_| Vec::new(),
            );
            assert_eq!(damage, oracle.update(&next.flattened(), width, 100, bounds));
            assert_eq!(tracker.bounds, oracle.bounds);
            assert_eq!(tracker.contexts, oracle.contexts);
            previous = current;
            old = next;
        }
    }

    #[test]
    fn display_damage_is_not_the_acquired_buffers_damage() {
        let (a, b) = (scene(10.), scene(40.));
        let mut buffer_a = SceneDamageTracker::default();
        let mut buffer_b = SceneDamageTracker::default();
        let mut display = SceneDamageTracker::default();
        buffer_a.update(&a, 100, 100, bounds);
        display.update(&a, 100, 100, bounds);
        buffer_b.update(&b, 100, 100, bounds);
        display.update(&b, 100, 100, bounds);
        assert_eq!(buffer_a.update(&a, 100, 100, bounds), DamageRegion::Empty);
        let DamageRegion::Rect(r) = display.update(&a, 100, 100, bounds) else {
            panic!()
        };
        assert!(r.x0 <= 10. && r.x1 >= 50.);
    }

    #[test]
    fn deleting_a_command_inside_a_shifted_suffix_damages_the_open_group() {
        use crate::filter::{BlurEdge, GaussianBlur};

        let frame = |include_first: bool| {
            let mut frame = Scene::new();
            frame.push_layer(
                peniko::BlendMode::default(),
                1.,
                Affine::IDENTITY,
                &Rect::new(5., 5., 55., 55.),
                Some(GaussianBlur {
                    sigma: 2.,
                    edge: BlurEdge::Transparent,
                }),
            );
            for x in [10., 23.].into_iter().skip(usize::from(!include_first)) {
                frame.fill_shape(Color::WHITE, &Rect::new(x, 12., x + 4., 16.));
            }
            frame.pop_layer();
            frame.fill_shape(Color::BLACK, &Rect::new(65., 0., 100., 100.));
            frame
        };
        let mut tracker = SceneDamageTracker::default();
        tracker.set_isolated_gaussian_damage(true);
        tracker.update(&frame(true), 100, 100, bounds);
        let damage = tracker.update(&frame(false), 100, 100, bounds);
        assert_eq!(damage, DamageRegion::Rect(Rect::new(4., 4., 56., 56.)));
    }
}
