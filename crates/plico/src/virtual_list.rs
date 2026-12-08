use crate::{Align, Animation, Key, Layout, Motion, Snap, UiContext, widgets::column};
use std::ops::Range;

mod page;
pub(crate) use page::ListPage;
pub(crate) mod row_snap;
pub(crate) use row_snap::VirtualSnapRows;
use row_snap::{SnapGeometry, SnapTargets};

mod row_moves;
use row_moves::{RowMoves, Window as MoveWindow};

// Variable-height indexing follows MyGO ui/list.go's sparse 64-row blocks:
// https://github.com/egoist/mygo (MIT), revision
// 6bd276dda679449336f68277eaaa988e1fadc54b. See licenses/MyGo-MIT.txt.
const HEIGHT_BLOCK: usize = 64;
const KEY_SEARCH: usize = 1_000;
const HEADER_SEARCH: usize = 100_000;
const FOLLOW_CHANNEL: &str = "virtual-list.follow-end";

#[derive(Clone, Debug, Default, PartialEq)]
struct HeaderCache {
    row: Option<usize>,
    from: usize,
    stop: usize,
    valid: bool,
}

impl HeaderCache {
    fn invalidate(&mut self) {
        self.valid = false;
    }
}

// This is MyGO ListState.headerAbove translated to indices and Option. The
// cache makes the common steady-state lookup constant time, while the initial
// or invalidated search remains bounded for pathological data sets.
fn header_above(
    cache: &mut HeaderCache,
    is_header: &mut impl FnMut(usize) -> bool,
    index: usize,
    count: usize,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let index = index.min(count - 1);
    let cached_row_is_valid = cache.row.is_none_or(|row| row < count && is_header(row));
    if cache.valid && cached_row_is_valid {
        if index >= cache.from && index - cache.from <= HEADER_SEARCH {
            for row in (cache.from.saturating_add(1)..=index).rev() {
                if is_header(row) {
                    *cache = HeaderCache {
                        row: Some(row),
                        from: index,
                        stop: row,
                        valid: true,
                    };
                    return Some(row);
                }
            }
            cache.from = index;
            return cache.row;
        }
        if (cache.stop..=cache.from).contains(&index) && (cache.row.is_some() || cache.stop == 0) {
            return cache.row;
        }
    }
    let stop = index.saturating_sub(HEADER_SEARCH);
    for row in (stop..=index).rev() {
        if is_header(row) {
            *cache = HeaderCache {
                row: Some(row),
                from: index,
                stop: row,
                valid: true,
            };
            return Some(row);
        }
    }
    *cache = HeaderCache {
        row: None,
        from: index,
        stop,
        valid: true,
    };
    None
}

#[derive(Clone, Debug, PartialEq)]
struct HeightBlock {
    values: [f32; HEIGHT_BLOCK],
    known: u64,
    sum: Option<f64>,
}

impl Default for HeightBlock {
    fn default() -> Self {
        Self {
            values: [0.; HEIGHT_BLOCK],
            known: 0,
            sum: Some(0.),
        }
    }
}

impl HeightBlock {
    fn measured(&self, row: usize) -> Option<f64> {
        (self.known & (1_u64 << row) != 0).then(|| f64::from(self.values[row]))
    }

    fn total(&mut self) -> f64 {
        *self.sum.get_or_insert_with(|| {
            let mut known = self.known;
            let mut sum = 0.;
            while known != 0 {
                sum += f64::from(self.values[known.trailing_zeros() as usize]);
                known &= known - 1;
            }
            sum
        })
    }
}

/// Sparse measured heights, shared by the immediate and retained virtual lists.
#[doc(hidden)]
#[derive(Debug)]
pub struct VariableHeights {
    count: usize,
    ids: Vec<usize>,
    blocks: Vec<HeightBlock>,
    estimate: f32,
    fixed_estimate: bool,
    prefix_sum: Vec<f64>,
    prefix_count: Vec<usize>,
    // Entries through this prefix remain valid. Rebuild from the first
    // changed block, retaining the original addition order.
    dirty_from: Option<usize>,
}

impl VariableHeights {
    fn new(count: usize, estimate: f32) -> Self {
        Self {
            count,
            ids: Vec::new(),
            blocks: Vec::new(),
            estimate,
            fixed_estimate: false,
            prefix_sum: vec![0.],
            prefix_count: vec![0],
            dirty_from: None,
        }
    }

    /// Use a fixed estimate for unmeasured rows.
    pub fn with_estimate(count: usize, estimate: f32) -> Self {
        Self {
            fixed_estimate: true,
            ..Self::new(count, estimate)
        }
    }

    fn block(&self, id: usize) -> Result<usize, usize> {
        self.ids.binary_search(&id)
    }

    fn index(&mut self) {
        let Some(start) = self.dirty_from.take() else {
            return;
        };
        self.prefix_sum.truncate(start + 1);
        self.prefix_count.truncate(start + 1);
        let mut sum = self.prefix_sum[start];
        let mut count = self.prefix_count[start];
        for block in &mut self.blocks[start..] {
            sum += block.total();
            count += block.known.count_ones() as usize;
            self.prefix_sum.push(sum);
            self.prefix_count.push(count);
        }
    }

    fn invalidate_from(&mut self, block: usize) {
        self.dirty_from = Some(self.dirty_from.map_or(block, |pending| pending.min(block)));
    }

    fn average(&mut self) -> f64 {
        self.index();
        if self.fixed_estimate {
            return f64::from(self.estimate);
        }
        let measured = self.prefix_count.last().copied().unwrap_or(0);
        if measured == 0 {
            f64::from(self.estimate)
        } else {
            self.prefix_sum.last().copied().unwrap_or(0.) / measured as f64
        }
    }

    fn height(&mut self, index: usize) -> f64 {
        if let Ok(at) = self.block(index / HEIGHT_BLOCK)
            && let Some(height) = self.blocks[at].measured(index % HEIGHT_BLOCK)
        {
            return height;
        }
        self.average()
    }

    fn block_top(&self, id: usize, at: usize, average: f64) -> f64 {
        self.prefix_sum[at] + (id * HEIGHT_BLOCK - self.prefix_count[at]) as f64 * average
    }

    /// Pixel offset of the row or end of the list.
    pub fn top(&mut self, index: usize) -> f64 {
        let index = index.min(self.count);
        let average = self.average();
        let block_id = index / HEIGHT_BLOCK;
        let within = index % HEIGHT_BLOCK;
        let at = self.block(block_id).unwrap_or_else(|at| at);
        let mut y = self.block_top(block_id, at, average);
        if self.ids.get(at) == Some(&block_id) {
            let block = &self.blocks[at];
            for row in 0..within {
                y += block.measured(row).unwrap_or(average);
            }
        } else {
            y += within as f64 * average;
        }
        y
    }

    /// Index of the row containing a pixel offset.
    pub fn row_at(&mut self, y: f64) -> usize {
        if self.count == 0 {
            return 0;
        }
        let y = y.max(0.);
        let average = self.average();
        // Find the measured blocks bracketing y. Any block strictly between
        // them has the same measured prefix, so its start needs no lookup.
        let mut lo = 0;
        let mut hi = self.ids.len();
        while lo < hi {
            let middle = lo + (hi - lo) / 2;
            if self.block_top(self.ids[middle], middle, average) <= y {
                lo = middle + 1;
            } else {
                hi = middle;
            }
        }
        let after = lo;
        let before = after.checked_sub(1).map(|at| self.ids[at]);
        let mut low = before.unwrap_or(0);
        let mut high = self
            .ids
            .get(after)
            .map_or((self.count - 1) / HEIGHT_BLOCK, |id| {
                // The first measured block can be block zero.
                id.saturating_sub(1)
            });
        while low < high {
            let middle = (low + high).div_ceil(2);
            if self.block_top(middle, after, average) <= y {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        // The rows below the selected block's start share one lookup and
        // one estimate. Add in order to preserve behavior at row edges.
        let block = after - usize::from(before == Some(low));
        let mut top = self.block_top(low, block, average);
        let measured = (self.ids.get(block) == Some(&low)).then(|| &self.blocks[block]);
        let first = low * HEIGHT_BLOCK;
        let rows = (self.count - first).min(HEIGHT_BLOCK);
        for row in 0..rows - 1 {
            top += measured
                .and_then(|block| block.measured(row))
                .unwrap_or(average);
            if top > y {
                return first + row;
            }
        }
        first + (rows - 1)
    }

    /// Record the height after layout and report whether it changed.
    pub fn set(&mut self, index: usize, height: f32) -> bool {
        if index >= self.count || !height.is_finite() || height <= 0. {
            return false;
        }
        let block_id = index / HEIGHT_BLOCK;
        let within = index % HEIGHT_BLOCK;
        let at = match self.block(block_id) {
            Ok(at) => at,
            Err(at) => {
                self.ids.insert(at, block_id);
                self.blocks.insert(at, HeightBlock::default());
                at
            }
        };
        let block = &mut self.blocks[at];
        let bit = 1_u64 << within;
        if block.known & bit != 0 && block.values[within] == height {
            return false;
        }
        block.known |= bit;
        block.values[within] = height;
        block.sum = None;
        self.invalidate_from(at);
        true
    }

    /// Change the row count, dropping truncated measurements.
    pub fn resize(&mut self, count: usize) {
        let block_count = count.div_ceil(HEIGHT_BLOCK);
        let keep = self.ids.partition_point(|id| *id < block_count);
        if keep < self.blocks.len() {
            self.ids.truncate(keep);
            self.blocks.truncate(keep);
            self.invalidate_from(keep);
        }
        if !count.is_multiple_of(HEIGHT_BLOCK)
            && let Ok(at) = self.block(block_count.saturating_sub(1))
        {
            let block = &mut self.blocks[at];
            let known = block.known & ((1_u64 << (count % HEIGHT_BLOCK)) - 1);
            if known != block.known {
                block.known = known;
                block.sum = None;
                self.invalidate_from(at);
            }
        }
        self.count = count;
    }

    fn shift(&mut self, delta: isize) {
        if delta == 0 || self.blocks.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.ids);
        let blocks = std::mem::take(&mut self.blocks);
        self.ids.reserve(ids.len());
        self.blocks.reserve(blocks.len());
        self.invalidate_from(0);
        let whole = delta.div_euclid(HEIGHT_BLOCK as isize);
        let offset = delta.rem_euclid(HEIGHT_BLOCK as isize) as usize;
        let split = HEIGHT_BLOCK - offset;
        for (id, block) in ids.into_iter().zip(blocks) {
            // Block IDs and the shifted distance are both row indices
            // divided by HEIGHT_BLOCK, so their signed sum cannot overflow.
            let first = id as isize + whole;
            self.append_shifted(first, offset, &block.values[..split], block.known << offset);
            if offset != 0 {
                self.append_shifted(first + 1, 0, &block.values[split..], block.known >> split);
            }
        }
    }

    fn append_shifted(&mut self, id: isize, offset: usize, values: &[f32], known: u64) {
        let Some(id) = usize::try_from(id)
            .ok()
            .filter(|&id| id < self.count.div_ceil(HEIGHT_BLOCK))
        else {
            return;
        };
        let remaining = self.count - id * HEIGHT_BLOCK;
        let known = if remaining < HEIGHT_BLOCK {
            known & ((1 << remaining) - 1)
        } else {
            known
        };
        if known == 0 {
            return;
        }
        // The source blocks are sorted. Adjacent pieces may share a target
        // block, but never overlap inside it.
        if self.ids.last() != Some(&id) {
            self.ids.push(id);
            self.blocks.push(HeightBlock::default());
        }
        let block = self.blocks.last_mut().unwrap();
        block.values[offset..][..values.len()].copy_from_slice(values);
        block.known |= known;
        block.sum = None;
    }
}

#[derive(Debug)]
struct VariableListState {
    heights: VariableHeights,
    anchor: usize,
    anchor_key: Option<Key>,
    follow: FollowEndState,
    headers: HeaderCache,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct FollowEndState {
    extent: f32,
    viewport_height: f32,
    following: bool,
    enabled: bool,
    started: bool,
    observed_offset: Option<f32>,
    written_offset: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct FixedListState {
    follow: FollowEndState,
    anchor: usize,
    anchor_key: Option<Key>,
    count: usize,
    headers: HeaderCache,
}

impl FollowEndState {
    fn observe(&mut self, enabled: bool, observed_offset: Option<f32>) -> f32 {
        let offset = observed_offset.unwrap_or(0.);
        if enabled {
            if !self.started || !self.enabled {
                self.following = true;
            } else if observed_offset.is_some()
                && observed_offset
                    .zip(self.observed_offset)
                    .is_none_or(|(current, previous)| (current - previous).abs() > 0.01)
            {
                let was_our_write = self
                    .written_offset
                    .is_some_and(|written| (offset - written).abs() <= 0.5);
                if !was_our_write {
                    let previous_end = (self.extent - self.viewport_height).max(0.);
                    self.following = (offset - previous_end).abs() <= 0.5;
                }
            }
        } else {
            self.following = false;
        }
        self.enabled = enabled;
        if let Some(observed_offset) = observed_offset {
            self.observed_offset = Some(observed_offset);
        }
        offset
    }

    fn target(&self, extent: f32, viewport_height: f32) -> Option<f32> {
        self.following.then(|| (extent - viewport_height).max(0.))
    }

    fn suspend(&mut self) {
        self.following = false;
    }

    fn wrote(&mut self, offset: f32) {
        self.written_offset = Some(offset);
    }

    fn finish(&mut self, extent: f32, viewport_height: f32) {
        self.extent = extent;
        self.viewport_height = viewport_height;
        self.started = true;
    }
}

fn apply_follow_target(
    cx: &mut UiContext<'_>,
    state: &mut FollowEndState,
    animation: Option<Animation>,
    offset: f32,
    extent: f32,
    viewport_height: f32,
) -> f32 {
    let Some(target) = state.target(extent, viewport_height) else {
        if animation.is_some() {
            cx.jump(FOLLOW_CHANNEL, offset);
        }
        return offset;
    };
    let next = animation.map_or(target, |animation| {
        cx.animate_to(FOLLOW_CHANNEL, target, animation)
    });
    if (next - offset).abs() > 0.01 {
        cx.scroll_to_y(next);
    }
    state.wrote(next);
    next
}

fn find_key_near<K: Into<Key>>(
    key: &mut impl FnMut(usize) -> K,
    needle: Key,
    near: usize,
    count: usize,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let near = near.min(count - 1);
    for distance in 0..=KEY_SEARCH {
        let low = near.checked_sub(distance);
        let high = near.checked_add(distance).filter(|index| *index < count);
        if let Some(index) = low
            && key(index).into() == needle
        {
            return Some(index);
        }
        if distance > 0
            && let Some(index) = high
            && key(index).into() == needle
        {
            return Some(index);
        }
        if low.is_none() && high.is_none() {
            break;
        }
    }
    None
}

impl VariableListState {
    fn new(count: usize, estimate: f32) -> Self {
        Self {
            heights: VariableHeights::new(count, estimate),
            anchor: 0,
            anchor_key: None,
            follow: FollowEndState::default(),
            headers: HeaderCache::default(),
        }
    }
}

struct ListOptions {
    height: f32,
    fill: bool,
    overscan: usize,
    reveal: Option<usize>,
    keep: Option<usize>,
    follow_end: bool,
    follow_animation: Option<Animation>,
    move_animation: Option<Animation>,
    snap: Snap,
    snap_align: Align,
    snap_targets: Option<SnapTargets>,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self {
            height: 240.,
            fill: false,
            overscan: 2,
            reveal: None,
            keep: None,
            follow_end: false,
            follow_animation: None,
            move_animation: None,
            snap: Snap::None,
            snap_align: Align::Start,
            snap_targets: None,
        }
    }
}

struct RowMount<'a> {
    window: &'a MoveWindow,
    moves: Option<&'a RowMoves>,
    pinned_header: Option<usize>,
    keep: Option<usize>,
    snap: Option<(Align, Option<&'a SnapTargets>)>,
    fixed_height: Option<f32>,
}

/// Fixed-height list. Rows outside the window are unmounted; keep their state in
/// the application, keyed by business identity. Heights are logical pixels.
pub struct VirtualList<'u, 'e> {
    layout: crate::Layout<'u, 'e>,
    count: usize,
    row_height: f32,
    options: ListOptions,
    pub(crate) page: Option<crate::LocalState<Option<ListPage>>>,
}
#[derive(Debug, Clone)]
pub struct VirtualListResponse {
    pub rendered: Range<usize>,
    pub offset: f32,
}
impl<'u, 'e> crate::ImplicitKey for VirtualList<'u, 'e> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}
macro_rules! virtual_list_options {
    ($keep_visibility:vis) => {
        /// Read and control the list's scrolling offset in logical pixels.
        pub fn track_scroll(mut self, state: &crate::ScrollState) -> Self {
            self.layout = self.layout.track_scroll(state);
            self
        }

        pub fn height(mut self, height: f32) -> Self {
            assert!(
                height.is_finite() && height > 0.,
                "list height must be finite and positive"
            );
            self.options.height = height;
            self
        }

        /// Grow to fill the parent's remaining height instead of a fixed viewport.
        /// Windowing uses the viewport height observed on the previous frame; the
        /// `height` value remains the fallback until the host reports one.
        pub fn fill(mut self) -> Self {
            self.options.fill = true;
            self
        }

        /// Make each row a vertical snap target, including unmounted rows.
        pub fn scroll_snap(mut self, mode: crate::Snap) -> Self {
            self.options.snap = mode;
            self
        }

        /// Set the alignment of row snap targets. Defaults to start.
        pub fn snap_align(mut self, align: crate::Align) -> Self {
            assert!(matches!(
                align,
                crate::Align::Start | crate::Align::Center | crate::Align::End
            ));
            self.options.snap_align = align;
            self
        }

        /// Restrict snapping to these row indices, each with its own alignment.
        /// Later entries override earlier entries for the same row.
        /// Without this call, all rows use the alignment set by `snap_align`.
        pub fn snap_targets(
            mut self,
            targets: impl IntoIterator<Item = (usize, crate::Align)>,
        ) -> Self {
            self.options.snap_targets = Some(SnapTargets::new(targets, self.count));
            self
        }

        pub fn overscan(mut self, rows: usize) -> Self {
            self.options.overscan = rows;
            self
        }

        /// Start at the end and follow appended rows until the user scrolls away.
        pub fn follow_end(mut self) -> Self {
            self.options.follow_end = true;
            self
        }

        /// Follow the end through a shared keyed animation channel. Retargeting an
        /// in-flight append remains continuous; reduced motion snaps to the end.
        pub fn follow_end_with(mut self, animation: Animation) -> Self {
            self.options.follow_end = true;
            self.options.follow_animation = Some(animation);
            self
        }

        /// Animate displacement of mounted rows after inserts, removals, or reordering.
        /// The key passed to `rows` must identify an item across edits.
        pub fn move_animation(mut self, animation: Animation) -> Self {
            self.options.move_animation = Some(animation);
            self
        }

        pub fn width(mut self, width: f32) -> Self {
            self.layout = self.layout.width(width);
            self
        }

        /// Size the viewport across its parent, including zero-basis growing cells.
        pub fn width_percent(mut self, width: f32) -> Self {
            self.layout = self.layout.width_percent(width);
            self
        }

        /// Keep one additional keyed row outside the contiguous window without
        /// changing its scroll position.
        $keep_visibility fn keep_row(mut self, index: Option<usize>) -> Self {
            self.options.keep = index;
            self
        }

        /// Declare the rendered rows with unique business keys.
        pub fn rows<K: Into<Key>>(
            self,
            key: impl FnMut(usize) -> K,
            build: impl FnMut(&mut UiContext<'_>, usize),
        ) -> VirtualListResponse {
            self.rows_impl(key, None::<fn(usize) -> bool>, build)
        }

        /// Keep the current section header mounted and pinned. A following
        /// header pushes the previous one away. Lookup scans at most 100,000
        /// rows after invalidation.
        pub fn rows_with_headers<K: Into<Key>>(
            self,
            key: impl FnMut(usize) -> K,
            is_header: impl FnMut(usize) -> bool,
            build: impl FnMut(&mut UiContext<'_>, usize),
        ) -> VirtualListResponse {
            self.rows_impl(key, Some(is_header), build)
        }
    };
}

fn list_viewport<'u, 'e>(
    layout: Layout<'u, 'e>,
    fill: bool,
    height: f32,
    snap: Snap,
) -> Layout<'u, 'e> {
    layout
        .height(if fill { 0. } else { height })
        .grow(if fill { 1. } else { 0. })
        .shrink(0.)
        .scroll_y(true)
        .scroll_snap(snap)
        .motion(Motion::None)
}

fn sync_snap_rows(
    cx: &mut UiContext<'_>,
    mode: Snap,
    align: Align,
    targets: &Option<SnapTargets>,
    geometry: impl FnOnce() -> SnapGeometry,
) {
    if mode == Snap::None {
        cx.engine.virtual_snap_rows.remove(&cx.parent);
        return;
    }
    VirtualSnapRows {
        epoch: cx.engine.epoch,
        align,
        targets: targets.clone(),
        geometry: geometry(),
    }
    .register(cx);
}

#[inline]
fn place_row<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    key_and_offset: (Key, f32),
    alignment: Option<Align>,
    top: Option<f32>,
    is_header: impl FnOnce() -> bool,
    fixed_height: Option<f32>,
) -> Layout<'u, 'e> {
    let (key, offset) = key_and_offset;
    let mut layout = column(cx)
        .key(key)
        .width_percent(100.)
        .shrink(0.)
        .motion(Motion::None);
    if let Some(height) = fixed_height {
        layout = layout.height(height).clip(true);
    }
    if let Some(align) = alignment {
        layout = layout.snap_align_y(align);
    }
    if let Some(top) = top {
        layout.absolute(0., top)
    } else if is_header() {
        layout.sticky(0.).sticky_push(true)
    } else if offset != 0. {
        layout.translate(0., offset)
    } else {
        layout
    }
}

#[inline]
fn mount_rows(
    cx: &mut UiContext<'_>,
    mount: RowMount<'_>,
    mut space: impl FnMut(usize, usize) -> f32,
    mut key: impl FnMut(usize) -> Key,
    mut header: Option<impl FnMut(usize) -> bool>,
    mut build: impl FnMut(&mut UiContext<'_>, usize),
) {
    let RowMount {
        window,
        moves,
        pinned_header,
        keep,
        snap,
        fixed_height,
    } = mount;
    let [rows, before, before_header, after_header, after] = if fixed_height.is_some() {
        [
            "vlist-rows",
            "vlist-before",
            "vlist-before-header",
            "vlist-before-rows",
            "vlist-after",
        ]
    } else {
        [
            "variable-vlist-rows",
            "variable-vlist-before",
            "variable-vlist-before-header",
            "variable-vlist-before-rows",
            "variable-vlist-after",
        ]
    };
    let mut row = |cx: &mut UiContext<'_>, index, top| {
        let id = moves
            .and_then(|moves| moves.row(index))
            .unwrap_or_else(|| (key(index), 0.));
        let alignment = snap.and_then(|(align, targets)| {
            targets.map_or(Some(align), |targets| targets.alignment(index))
        });
        place_row(
            cx,
            id,
            alignment,
            top,
            || header.as_mut().is_some_and(|header| header(index)),
            fixed_height,
        )
        .children(|cx| build(cx, index));
    };
    let Range { start, end } = window.range;
    if let Some(header) = pinned_header.filter(|&header| header < start) {
        spacer(cx, before_header, space(0, header));
        cx.keyed(rows, |cx| row(cx, header, None));
        spacer(cx, after_header, space(header + 1, start));
    } else {
        spacer(cx, before, space(0, start));
    }
    // Business keys belong to a separate scope from the spacer identities.
    cx.keyed(rows, |cx| {
        for index in start..end {
            row(cx, index, None);
        }
        if let Some(index) = keep.filter(|&index| {
            index < window.count && !(start..end).contains(&index) && pinned_header != Some(index)
        }) {
            row(cx, index, Some(space(0, index)));
        }
    });
    spacer(cx, after, space(end, window.count));
}

fn spacer(cx: &mut UiContext<'_>, key: &'static str, height: f32) {
    column(cx)
        .key(key)
        .height(height)
        .shrink(0.)
        .children(|_| {});
}

impl<'u, 'e> VirtualList<'u, 'e> {
    virtual_list_options!(pub(crate));

    pub(crate) fn new(cx: &'u mut UiContext<'e>, count: usize, row_height: f32) -> Self {
        assert!(
            row_height.is_finite() && row_height > 0.,
            "row height must be finite and positive"
        );
        assert!(
            (count as f64 * row_height as f64) <= f32::MAX as f64,
            "list extent exceeds layout coordinates"
        );
        Self {
            layout: column(cx),
            count,
            row_height,
            options: ListOptions::default(),
            page: None,
        }
    }

    /// Reveal a row without moving keyboard focus. Pass Some only on selection
    /// changes; None leaves wheel/trackpad scrolling under the user's control.
    pub fn reveal(mut self, index: Option<usize>) -> Self {
        self.options.reveal = index;
        self
    }

    fn rows_impl<K: Into<Key>>(
        self,
        mut key: impl FnMut(usize) -> K,
        mut is_header: Option<impl FnMut(usize) -> bool>,
        build: impl FnMut(&mut UiContext<'_>, usize),
    ) -> VirtualListResponse {
        let Self {
            layout,
            count,
            row_height,
            options,
            page,
        } = self;
        let ListOptions {
            height,
            fill,
            overscan,
            reveal,
            keep,
            follow_end,
            follow_animation,
            move_animation,
            snap,
            snap_align,
            snap_targets,
        } = options;
        list_viewport(layout, fill, height, snap)
            .children(|cx| {
                let state = cx.state(FixedListState::default);
                sync_snap_rows(cx, snap, snap_align, &snap_targets, || {
                    SnapGeometry::Fixed {
                        count,
                        stride: row_height,
                    }
                });
                let mut list = state.get();
                if list.count != count {
                    list.count = count;
                    list.headers.invalidate();
                }
                let viewport = cx.scroll_viewport();
                let height = if fill {
                    viewport.map_or(height, |v| v[1].max(1.))
                } else {
                    height
                };
                let observed_offset = viewport.map(|value| value[0]);
                let extent = count as f32 * row_height;
                let mut offset = list
                    .follow
                    .observe(follow_end, observed_offset)
                    .clamp(0., (extent - height).max(0.));
                if let Some(anchor_key) = list.anchor_key.filter(|_| count > 0) {
                    let moved_anchor = find_key_near(&mut key, anchor_key, list.anchor, count);
                    if let Some(new_anchor) = moved_anchor.filter(|index| *index != list.anchor) {
                        offset = (offset
                            + (new_anchor as f64 - list.anchor as f64) as f32 * row_height)
                            .clamp(0., (extent - height).max(0.));
                        list.anchor = new_anchor;
                        list.headers.invalidate();
                        list.follow.wrote(offset);
                        cx.scroll_to_y(offset);
                    }
                }
                offset = apply_follow_target(
                    cx,
                    &mut list.follow,
                    follow_animation,
                    offset,
                    extent,
                    height,
                );
                let mut jumped = false;
                if let Some(index) = reveal.filter(|i| *i < count) {
                    let top = index as f32 * row_height;
                    let bottom = top + row_height;
                    let header = is_header
                        .as_mut()
                        .and_then(|header| header_above(&mut list.headers, header, index, count));
                    let clearance = if header.is_some_and(|header| header < index) {
                        row_height
                    } else {
                        0.
                    };
                    let target = if top < offset + clearance {
                        top - clearance
                    } else if bottom > offset + height {
                        bottom - height
                    } else {
                        offset
                    };
                    if target != offset {
                        jumped = true;
                        list.follow.suspend();
                        offset = target.clamp(0., (count as f32 * row_height - height).max(0.));
                        if follow_animation.is_some() {
                            cx.jump(FOLLOW_CHANNEL, offset);
                        }
                        list.follow.wrote(offset);
                        cx.engine.scroll_requests.insert(cx.parent, offset);
                        cx.engine.set_scroll_viewport(cx.parent, offset, height);
                    }
                }
                list.follow.finish(extent, height);
                let rendered = crate::VisibleRegion::from_rect([0., offset, 1., offset + height])
                    .rows(count, row_height, overscan);
                let mut window = MoveWindow {
                    range: rendered,
                    count,
                    offset,
                    observed_offset,
                    viewport: height,
                    extent,
                    jumped,
                    following: follow_animation.is_some() && list.follow.following,
                    variable: false,
                };
                let moves = move_animation.map(|animation| {
                    RowMoves::begin(cx, animation, &mut window, &mut key, |index| {
                        (index as f32 * row_height, row_height)
                    })
                });
                let moves = moves.as_ref().map(|state| state.value.borrow());
                let Range { start, end } = window.range;
                let anchor = if count == 0 {
                    0
                } else {
                    (offset / row_height).floor() as usize
                }
                .min(count.saturating_sub(1));
                list.anchor = anchor;
                list.anchor_key = (anchor < count).then(|| key(anchor).into());
                let pinned_header = is_header
                    .as_mut()
                    .and_then(|header| header_above(&mut list.headers, header, anchor, count));
                // `list` only records the observation and anchor already used
                // above. Like MyGO's ListState, retaining that frame-local
                // bookkeeping must not schedule a second declaration.
                state.commit(list);
                mount_rows(
                    cx,
                    RowMount {
                        window: &window,
                        moves: moves.as_deref(),
                        pinned_header,
                        keep,
                        snap: (snap != Snap::None).then_some((snap_align, snap_targets.as_ref())),
                        fixed_height: Some(row_height),
                    },
                    |from, to| (to - from) as f32 * row_height,
                    |index| key(index).into(),
                    is_header,
                    build,
                );
                if let Some(page) = page {
                    *page.value.borrow_mut() = Some(ListPage::fixed(
                        cx.parent, count, row_height, offset, height,
                    ));
                }
                VirtualListResponse {
                    rendered: start..end,
                    offset,
                }
            })
            .inner
    }
}

/// Variable-height virtual list with sparse host measurements.
///
/// Visible rows are measured after layout. Unseen rows use the average of the
/// measured rows, falling back to `estimated_row_height` until the first
/// measurement. The scroll anchor is corrected when overscan rows above the
/// viewport resolve to a different height.
pub struct VariableVirtualList<'u, 'e> {
    layout: crate::Layout<'u, 'e>,
    count: usize,
    estimated_row_height: f32,
    reveal_region: Option<Range<f32>>,
    center_reveal: bool,
    scroll_delta: f32,
    options: ListOptions,
    pub(crate) page: Option<crate::LocalState<Option<ListPage>>>,
}

impl<'u, 'e> crate::ImplicitKey for VariableVirtualList<'u, 'e> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<'u, 'e> VariableVirtualList<'u, 'e> {
    virtual_list_options!(pub);

    pub(crate) fn new(cx: &'u mut UiContext<'e>, count: usize, estimated_row_height: f32) -> Self {
        assert!(
            estimated_row_height.is_finite() && estimated_row_height > 0.,
            "estimated row height must be finite and positive"
        );
        Self {
            layout: column(cx),
            count,
            estimated_row_height,
            reveal_region: None,
            center_reveal: false,
            scroll_delta: 0.,
            options: ListOptions::default(),
            page: None,
        }
    }

    pub fn reveal(mut self, index: Option<usize>) -> Self {
        self.options.reveal = index;
        self.reveal_region = None;
        self.center_reveal = false;
        self
    }

    /// Reveal a vertical span measured from the row's top in logical pixels.
    /// Useful for focusing content in a row taller than the viewport.
    pub fn reveal_region(mut self, index: usize, region: Range<f32>) -> Self {
        self.options.reveal = Some(index);
        self.reveal_region =
            (region.start.is_finite() && region.end.is_finite() && region.end > region.start)
                .then_some(region);
        self.center_reveal = false;
        self
    }

    /// Center the requested row when possible within the scroll range.
    pub fn reveal_centered(mut self, index: Option<usize>) -> Self {
        self.options.reveal = index;
        self.reveal_region = None;
        self.center_reveal = true;
        self
    }

    /// Move the viewport by logical pixels this frame, for example during an edge drag.
    pub fn scroll_by(mut self, delta: f32) -> Self {
        self.scroll_delta = delta;
        self
    }

    fn rows_impl<K: Into<Key>>(
        self,
        mut key: impl FnMut(usize) -> K,
        mut is_header: Option<impl FnMut(usize) -> bool>,
        mut build: impl FnMut(&mut UiContext<'_>, usize),
    ) -> VirtualListResponse {
        let Self {
            layout,
            count,
            estimated_row_height,
            reveal_region,
            center_reveal,
            scroll_delta,
            options,
            page,
        } = self;
        let ListOptions {
            height,
            fill,
            overscan,
            reveal,
            keep,
            follow_end,
            follow_animation,
            move_animation,
            snap,
            snap_align,
            snap_targets,
        } = options;
        list_viewport(layout, fill, height, snap)
            .children(|cx| {
                let state = cx.state(|| VariableListState::new(count, estimated_row_height));
                sync_snap_rows(cx, snap, snap_align, &snap_targets, || {
                    SnapGeometry::Variable(state.value.clone())
                });
                // This private slot belongs to this list instance. Keep sparse height
                // blocks and their prefix index in place as more rows are measured.
                let list: &mut VariableListState = &mut state.value.borrow_mut();
                list.heights.estimate = estimated_row_height;
                let viewport = cx.scroll_viewport();
                let viewport_height = if fill {
                    viewport.map_or(height, |value| value[1].max(1.))
                } else {
                    height
                };
                let observed_offset = viewport.map(|value| value[0]);
                let mut offset = list.follow.observe(follow_end, observed_offset);

                // Like MyGO, keep the item at the viewport's top stable when
                // rows are inserted or removed above it. Searching is bounded
                // so a pathological key callback cannot turn a frame into a
                // full-list scan.
                let old_count = list.heights.count;
                if old_count != count {
                    list.headers.invalidate();
                }
                let old_anchor = list.anchor.min(old_count.saturating_sub(1));
                let old_anchor_top = list.heights.top(old_anchor) as f32;
                let moved_anchor = list
                    .anchor_key
                    .and_then(|anchor_key| find_key_near(&mut key, anchor_key, list.anchor, count));
                if let Some(new_anchor) = moved_anchor.filter(|index| *index != list.anchor) {
                    list.heights.resize(count.max(old_count));
                    list.heights
                        .shift(new_anchor as isize - list.anchor as isize);
                    list.heights.resize(count);
                    list.anchor = new_anchor;
                    list.headers.invalidate();
                    let new_anchor_top = list.heights.top(new_anchor) as f32;
                    offset = (offset + new_anchor_top - old_anchor_top).max(0.);
                    cx.scroll_to_y(offset);
                } else {
                    list.heights.resize(count);
                    list.anchor = list.anchor.min(count.saturating_sub(1));
                }

                let extent = list.heights.top(count) as f32;
                offset = offset.clamp(0., (extent - viewport_height).max(0.));
                offset = apply_follow_target(
                    cx,
                    &mut list.follow,
                    follow_animation,
                    offset,
                    extent,
                    viewport_height,
                );
                if scroll_delta.is_finite() && scroll_delta != 0. {
                    let target =
                        (offset + scroll_delta).clamp(0., (extent - viewport_height).max(0.));
                    if target != offset {
                        list.follow.suspend();
                        offset = target;
                        cx.scroll_to_y(offset);
                    }
                }
                let mut jumped = false;
                if let Some(index) = reveal.filter(|index| *index < count) {
                    let row_top = list.heights.top(index) as f32;
                    let row_bottom = list.heights.top(index + 1) as f32;
                    let (top, bottom) = reveal_region.map_or((row_top, row_bottom), |region| {
                        (
                            (row_top + region.start).clamp(row_top, row_bottom),
                            (row_top + region.end).clamp(row_top, row_bottom),
                        )
                    });
                    let header = is_header
                        .as_mut()
                        .and_then(|header| header_above(&mut list.headers, header, index, count));
                    let clearance = header
                        .filter(|&header| header < index)
                        .map_or(0., |header| {
                            (list.heights.top(header + 1) - list.heights.top(header)) as f32
                        });
                    let target = if center_reveal {
                        (top + bottom - viewport_height - clearance) * 0.5
                    } else if top < offset + clearance {
                        top - clearance
                    } else if bottom > offset + viewport_height {
                        bottom - viewport_height
                    } else {
                        offset
                    };
                    if target != offset {
                        jumped = true;
                        list.follow.suspend();
                        offset = target.clamp(0., (extent - viewport_height).max(0.));
                        if follow_animation.is_some() {
                            cx.jump(FOLLOW_CHANNEL, offset);
                        }
                        list.follow.wrote(offset);
                        cx.scroll_to_y(offset);
                    }
                }
                let visible_start = list.heights.row_at(f64::from(offset));
                let visible_end = if count == 0 {
                    0
                } else {
                    (list.heights.row_at(f64::from(offset + viewport_height)) + 1).min(count)
                };
                let mut window = MoveWindow {
                    range: visible_start.saturating_sub(overscan)
                        ..visible_end.saturating_add(overscan).min(count),
                    count,
                    offset,
                    observed_offset,
                    viewport: viewport_height,
                    extent,
                    jumped,
                    following: follow_animation.is_some() && list.follow.following,
                    variable: true,
                };
                let moves = move_animation.map(|animation| {
                    RowMoves::begin(cx, animation, &mut window, &mut key, |index| {
                        (
                            list.heights.top(index) as f32,
                            list.heights.height(index) as f32,
                        )
                    })
                });
                let moves = moves.as_ref().map(|state| state.value.borrow());
                let Range { start, end } = window.range;
                let anchor_before = list.heights.top(visible_start) as f32;
                list.anchor = visible_start;
                list.anchor_key = (visible_start < count).then(|| key(visible_start).into());
                let pinned_header = is_header.as_mut().and_then(|header| {
                    header_above(&mut list.headers, header, visible_start, count)
                });

                let mut measurements = Vec::with_capacity(
                    end.saturating_sub(start) + usize::from(pinned_header.is_some()),
                );
                mount_rows(
                    cx,
                    RowMount {
                        window: &window,
                        moves: moves.as_deref(),
                        pinned_header,
                        keep,
                        snap: (snap != Snap::None).then_some((snap_align, snap_targets.as_ref())),
                        fixed_height: None,
                    },
                    |from, to| {
                        let top = list.heights.top(to);
                        if from == 0 {
                            top as f32
                        } else {
                            (top - list.heights.top(from)).max(0.) as f32
                        }
                    },
                    |index| key(index).into(),
                    is_header,
                    |cx, index| {
                        if let Some([_, measured]) = cx.layout_size() {
                            measurements.push((index, measured));
                        }
                        build(cx, index);
                    },
                );

                let mut measurements_changed = false;
                if !measurements.is_empty() {
                    for (index, height) in measurements {
                        measurements_changed |= list.heights.set(index, height);
                    }
                    let anchor_after = list.heights.top(visible_start) as f32;
                    let correction = anchor_after - anchor_before;
                    if correction.abs() > 0.01 && offset > 0. {
                        cx.scroll_to_y((offset + correction).max(0.));
                        if snap != crate::Snap::None {
                            cx.engine.virtual_snap_rebases.insert(cx.parent);
                        }
                    }
                }
                let measured_extent = list.heights.top(count) as f32;
                offset = apply_follow_target(
                    cx,
                    &mut list.follow,
                    follow_animation,
                    offset,
                    measured_extent,
                    viewport_height,
                );
                list.follow.finish(measured_extent, viewport_height);
                if measurements_changed {
                    // Only newly measured geometry needs a second declaration.
                    state.changed.set(true);
                }

                if let Some(page) = page {
                    *page.value.borrow_mut() = Some(ListPage::variable(
                        cx.parent,
                        state.value.clone(),
                        offset,
                        viewport_height,
                    ));
                }
                VirtualListResponse {
                    rendered: start..end,
                    offset,
                }
            })
            .inner
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn jumping_past_the_cached_interval_uses_the_destination_section() {
        let destination = HEADER_SEARCH + 100;
        for initial in [None, Some(0)] {
            let mut cache = HeaderCache::default();
            let mut header = |i| initial == Some(i) || i == destination - 1;
            assert_eq!(
                header_above(&mut cache, &mut header, 0, destination + 1),
                initial
            );
            assert_eq!(
                header_above(&mut cache, &mut header, destination, destination + 1),
                Some(destination - 1)
            );
        }
    }
}

#[cfg(test)]
mod variable_height_tests;
