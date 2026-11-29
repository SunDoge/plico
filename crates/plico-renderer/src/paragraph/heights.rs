use std::collections::HashMap;

/// Sparse Fenwick index of measured-height deltas over the body estimate.
/// Unvisited paragraphs require no layout or per-paragraph height storage.
#[derive(Default)]
pub struct ParagraphHeights {
    count: usize,
    estimate: f64,
    tree: HashMap<usize, f64>,
}

impl ParagraphHeights {
    /// Reset the index to uniformly estimated paragraph heights.
    pub fn reset(&mut self, count: usize, estimate: f32) {
        self.count = count;
        self.estimate = f64::from(estimate);
        self.tree.clear();
    }

    /// Replace one measured height. Missing heights use the estimate.
    pub fn set(&mut self, index: usize, old: Option<f32>, new: Option<f32>) {
        let delta = new.map_or(self.estimate, f64::from) - old.map_or(self.estimate, f64::from);
        let mut i = index + 1;
        while i <= self.count {
            let next = self.tree.entry(i).or_default();
            *next += delta;
            if next.abs() < f64::EPSILON {
                self.tree.remove(&i);
            }
            i += 1 << i.trailing_zeros();
        }
    }

    /// Return the content coordinate of a paragraph or the document end.
    pub fn top(&self, index: usize) -> f64 {
        let mut i = index.min(self.count);
        let mut y = self.estimate * i as f64;
        while i > 0 {
            y += self.tree.get(&i).copied().unwrap_or(0.);
            i &= i - 1;
        }
        y
    }

    /// Find the paragraph containing a content coordinate.
    pub fn at(&self, y: f64) -> usize {
        if self.count == 0 {
            return 0;
        }
        let mut index = 0;
        let mut sum = 0.;
        let mut step = 1 << self.count.ilog2();
        while step > 0 {
            let next = index + step;
            if next <= self.count {
                let end =
                    sum + self.estimate * step as f64 + self.tree.get(&next).copied().unwrap_or(0.);
                if end <= y {
                    index = next;
                    sum = end;
                }
            }
            step >>= 1;
        }
        index.min(self.count - 1)
    }
}
