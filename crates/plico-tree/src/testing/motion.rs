//! Deterministic work budgets, independent of CPU speed and refresh rate.
use super::{Duration, TreeTester, TreeView};

#[derive(Clone, Copy, Debug)]
pub struct MotionBudget {
    pub frames: usize,
    pub interval: Duration,
    pub layouts: usize,
    pub paints: usize,
    pub text_requests: u32,
    pub text_misses: u32,
    /// Maximum absolute change in any observed coordinate per sample.
    pub step: f64,
}

impl Default for MotionBudget {
    fn default() -> Self {
        Self {
            frames: 120,
            interval: Duration::from_millis(16),
            layouts: 0,
            paints: usize::MAX,
            text_requests: 0,
            text_misses: 0,
            step: f64::INFINITY,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MotionCost {
    pub layouts: usize,
    pub paints: usize,
    pub text_requests: u32,
    pub text_misses: u32,
    pub step: f64,
}

impl<V: TreeView> TreeTester<V> {
    /// Call after the target declaration. Enforce per-frame limits until settled.
    /// Return [] from observe for a work-only check.
    #[track_caller]
    pub fn assert_motion<const N: usize>(
        &mut self,
        budget: MotionBudget,
        mut observe: impl FnMut(&Self) -> [f64; N],
    ) -> Vec<MotionCost> {
        assert!(!budget.interval.is_zero());
        let mut samples = Vec::new();
        let mut previous = observe(self);
        assert!(self.frame_pending(), "expected motion to start");
        while self.frame_pending() {
            assert!(
                samples.len() < budget.frames,
                "motion still active after {} frames",
                budget.frames
            );
            let before = self.text.text_stats();
            self.advance(budget.interval);
            let after = self.text.text_stats();
            let current = observe(self);
            let mut step = 0f64;
            for (a, b) in previous.into_iter().zip(current) {
                assert!(a.is_finite() && b.is_finite(), "non-finite motion sample");
                step = step.max((b - a).abs());
            }
            let cost = MotionCost {
                layouts: self.source.tree.last_layout_runs(),
                paints: self.source.tree.last_paint_runs(),
                text_requests: (after.native - before.native)
                    + (after.fallbacks() - before.fallbacks())
                    + (after.explicit - before.explicit),
                text_misses: (after.native_misses - before.native_misses)
                    + (after.parley_misses - before.parley_misses),
                step,
            };
            assert!(
                cost.layouts <= budget.layouts
                    && cost.paints <= budget.paints
                    && cost.text_requests <= budget.text_requests
                    && cost.text_misses <= budget.text_misses
                    && step <= budget.step,
                "motion frame {} exceeded budget: {cost:?}, limits {budget:?}",
                samples.len() + 1
            );
            samples.push(cost);
            previous = current;
        }
        samples
    }
}
