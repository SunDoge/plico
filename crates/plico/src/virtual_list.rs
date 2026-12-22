pub(crate) mod row_snap;

const HEIGHT_BLOCK: usize = 64;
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

    #[cfg(test)]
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

    /// Seed exceptional rows without overwriting actual layout measurements.
    pub fn seed(&mut self, estimates: &[(usize, f32)]) {
        for &(index, height) in estimates {
            if let Ok(at) = self.block(index / HEIGHT_BLOCK)
                && self.blocks[at].measured(index % HEIGHT_BLOCK).is_some()
            {
                continue;
            }
            self.set(index, height);
        }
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

    /// Discard stale measurements while retaining storage for the next viewport.
    pub fn clear_measurements(&mut self) {
        self.ids.clear();
        self.blocks.clear();
        self.prefix_sum.truncate(1);
        self.prefix_count.truncate(1);
        self.dirty_from = None;
    }

    /// Change the row count, dropping truncated measurements.
    pub fn resize(&mut self, count: usize) {
        if count >= self.count {
            self.count = count;
            return;
        }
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

    #[cfg(test)]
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

    #[cfg(test)]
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

#[cfg(test)]
mod variable_height_tests;
