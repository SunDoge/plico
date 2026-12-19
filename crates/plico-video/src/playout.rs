//! Deadline-based playout for already decoded live video.

use std::{collections::VecDeque, time::Instant};

/// Bounded queue for a single stream in decode order. The host supplies the
/// clock and wakes at [Self::next_deadline] or when a frame arrives.
///
/// Push only independently displayable frames. Under pressure this preserves
/// the next deadline and the newest image, thinning intermediate frames.
/// Clear the queue on a seek or stream change.
pub struct LiveFrameQueue<T> {
    frames: VecDeque<(Instant, T)>,
    capacity: usize,
}

impl<T> LiveFrameQueue<T> {
    /// Panics if capacity is less than two.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity >= 2, "live video requires at least two slots");
        Self {
            frames: VecDeque::new(),
            capacity,
        }
    }

    /// A new frame supersedes older images scheduled at or after its deadline.
    /// This also handles a reduction in audio-sync delay without playing backwards.
    pub fn push(&mut self, deadline: Instant, frame: T) {
        while self.frames.back().is_some_and(|(at, _)| *at >= deadline) {
            self.frames.pop_back();
        }
        if self.frames.len() == self.capacity {
            // Discard the interior frame whose removal leaves the smallest gap.
            let index = (1..self.capacity)
                .min_by_key(|&i| {
                    let next = self.frames.get(i + 1).map_or(deadline, |entry| entry.0);
                    next.duration_since(self.frames[i - 1].0)
                })
                .unwrap();
            self.frames.remove(index);
        }
        self.frames.push_back((deadline, frame));
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.frames.front().map(|entry| entry.0)
    }

    /// Return the latest due image, skipping stale frames after a late wake.
    pub fn take_due(&mut self, now: Instant) -> Option<T> {
        let mut latest = None;
        while self.next_deadline().is_some_and(|at| at <= now) {
            latest = self.frames.pop_front();
        }
        latest.map(|(_, frame)| frame)
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn continuous_input_cannot_postpone_the_first_deadline() {
        let mut queue = LiveFrameQueue::new(4);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for i in 0..5 {
            queue.push(at(72 + i * 16), i);
            assert_eq!(queue.take_due(at(i * 16)), None);
        }
        assert_eq!(queue.frames.len(), 4);
        assert_eq!(queue.next_deadline(), Some(at(72)));
        assert_eq!(queue.take_due(at(72)), Some(0));
        assert_eq!(queue.take_due(at(160)), Some(4));
        assert_eq!(queue.next_deadline(), None);
    }

    #[test]
    fn earlier_deadline_replaces_obsolete_future_images() {
        let mut queue = LiveFrameQueue::new(3);
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        queue.push(now, 1);
        queue.push(later, 2);
        queue.push(now, 3);
        assert_eq!(queue.take_due(now), Some(3));
        assert_eq!(queue.take_due(later), None);
        queue.push(later, 4);
        queue.clear();
        assert_eq!(queue.next_deadline(), None);
    }

    #[test]
    fn late_wake_keeps_future_frame() {
        let mut queue = LiveFrameQueue::new(3);
        let now = Instant::now();
        for i in 0..3 {
            queue.push(now + Duration::from_millis(i), i);
        }
        assert_eq!(queue.take_due(now + Duration::from_millis(1)), Some(1));
        assert_eq!(queue.next_deadline(), Some(now + Duration::from_millis(2)));
    }
}
