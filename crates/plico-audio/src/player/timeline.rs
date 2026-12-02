//! MyGO audio/mixer.go: bound the history to the frames the output still holds.
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Timeline {
    mixed: u64,
    unheard: u64,
    marks: VecDeque<(u64, f64)>,
}
impl Timeline {
    pub fn discard(&mut self) {
        self.unheard = 0;
        self.marks.clear();
    }
    pub fn seek(&mut self) {
        self.marks.clear();
    }
    fn mark(&mut self, at: u64, source: f64) {
        if self.marks.back().is_some_and(|m| m.0 == at) {
            self.marks.pop_back();
        }
        self.marks.push_back((at, source));
    }
    pub fn record(&mut self, size: usize, advanced: usize, start: f64, end: f64, held: u64) {
        if held == 0 {
            self.discard();
        } else {
            self.mark(self.mixed, start);
            self.mark(self.mixed.saturating_add(advanced as u64), end);
            self.unheard = self.unheard.saturating_add(size as u64).min(held);
        }
        self.mixed = self.mixed.saturating_add(size as u64);
        let audible = self.mixed - self.unheard;
        while self.marks.get(1).is_some_and(|m| m.0 <= audible) {
            self.marks.pop_front();
        }
    }
    pub fn position(&self, current: f64) -> f64 {
        let Some(&(a, p)) = self.marks.front() else {
            return current;
        };
        let audible = self.mixed - self.unheard;
        if audible <= a {
            return p;
        }
        let Some(&(b, q)) = self.marks.get(1) else {
            return p;
        };
        p + (q - p) * (audible - a) as f64 / (b - a) as f64
    }
}
