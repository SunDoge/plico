use super::in_flight::InFlight;
use super::{ImageOutcome, Notify, RECENT, RETRY};
use crate::preload::Preload;
use std::{collections::HashMap, hash::Hash, sync::Arc, time::Duration};

pub(super) struct Job<K> {
    pub key: K,
    pub refresh: bool,
    generation: u64,
    pub(super) in_flight: InFlight,
}
pub(super) enum Work<K, T> {
    Preload(Preload),
    Load(Job<K>),
    Abandon(Vec<Notify<T>>),
}
enum Phase<T> {
    Loading {
        generation: u64,
        refresh: bool,
        in_flight: InFlight,
    },
    Ready {
        image: Arc<T>,
        bytes: usize,
    },
    Failed {
        message: String,
        at: Duration,
    },
}
pub(super) struct Entry<T> {
    pub used: Duration,
    phase: Phase<T>,
    waiters: Vec<Notify<T>>,
}
pub(super) struct Queue<K, T> {
    pub entries: HashMap<K, Entry<T>>,
    jobs: Vec<Job<K>>,
    preloads: Vec<Preload>,
    pub running: usize,
    generation: u64,
    held: u128,
    // Refresh or invalidation can leave an earlier timestamp until the next sweep.
    oldest_failure: Option<Duration>,
}

impl<K, T> Default for Queue<K, T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            jobs: Vec::new(),
            preloads: Vec::new(),
            running: 0,
            generation: 0,
            held: 0,
            oldest_failure: None,
        }
    }
}

impl<K: Clone + Hash + Eq, T> Queue<K, T> {
    pub fn cached(&mut self, key: &K, refresh: bool, now: Duration) -> Option<ImageOutcome<T>> {
        let entry = self.entries.get_mut(key)?;
        entry.used = now;
        if refresh {
            return None;
        }
        match &entry.phase {
            Phase::Ready { image, .. } => Some(ImageOutcome::Ready {
                image: image.clone(),
                wait: None,
            }),
            Phase::Failed { message, at } if now.saturating_sub(*at) < RETRY => {
                Some(ImageOutcome::Failed(message.clone()))
            }
            _ => None,
        }
    }

    pub fn subscribe(&mut self, key: K, refresh: bool, now: Duration, notify: Notify<T>) -> bool {
        if self.entries.len() > 2048
            && self
                .oldest_failure
                .is_some_and(|at| now.saturating_sub(at) >= RETRY)
        {
            self.oldest_failure = None;
            self.entries.retain(|_, entry| {
                if let Phase::Failed { at, .. } = entry.phase {
                    if now.saturating_sub(at) >= RETRY {
                        return false;
                    }
                    self.oldest_failure = Some(self.oldest_failure.map_or(at, |old| old.min(at)));
                }
                true
            });
        }
        let mut existing = self.entries.get_mut(&key);
        if let Some(entry) = &mut existing
            && matches!(entry.phase, Phase::Loading { refresh: forced, .. } if forced || !refresh)
        {
            entry.waiters.push(notify);
            return false;
        }

        self.generation += 1;
        let generation = self.generation;
        let in_flight = InFlight::default();
        if let Some(entry) = existing {
            entry.waiters.push(notify);
            match &entry.phase {
                Phase::Ready { bytes, .. } => self.held -= *bytes as u128,
                Phase::Loading { in_flight, .. } => in_flight.cancel(),
                Phase::Failed { .. } => {}
            }
            entry.phase = Phase::Loading {
                generation,
                refresh,
                in_flight: in_flight.clone(),
            };
        } else {
            self.entries.insert(
                key.clone(),
                Entry {
                    used: now,
                    phase: Phase::Loading {
                        generation,
                        refresh,
                        in_flight: in_flight.clone(),
                    },
                    waiters: vec![notify],
                },
            );
        }
        self.jobs.push(Job {
            key,
            refresh,
            generation,
            in_flight,
        });
        true
    }

    pub(super) fn preload(&mut self, job: Preload) {
        self.preloads.push(job);
    }

    pub fn next(&mut self, now: Duration) -> Option<Work<K, T>> {
        while let Some(job) = self.jobs.pop() {
            let Some(entry) = self.entries.get(&job.key) else {
                continue;
            };
            if !matches!(entry.phase,Phase::Loading{generation,..} if generation==job.generation) {
                continue;
            }
            if now.saturating_sub(entry.used) > RECENT {
                let entry = self.entries.remove(&job.key).unwrap();
                return Some(Work::Abandon(entry.waiters));
            }
            return Some(Work::Load(job));
        }
        // Keep the most recent work first within each stack. A speculative
        // download can use an idle slot after all visible work is dispatched.
        self.preloads.pop().map(Work::Preload)
    }

    pub fn finish(
        &mut self,
        job: Job<K>,
        result: Result<(Arc<T>, usize), String>,
        now: Duration,
        budget: usize,
    ) -> Option<(Vec<Notify<T>>, ImageOutcome<T>)> {
        let entry = self.entries.get_mut(&job.key)?;
        if !matches!(entry.phase,Phase::Loading{generation,..} if generation==job.generation) {
            return None;
        }
        let waiters = std::mem::take(&mut entry.waiters);
        let outcome = match result {
            Ok((image, bytes)) => {
                self.held += bytes as u128;
                let wait = Some(now.saturating_sub(entry.used));
                entry.phase = Phase::Ready {
                    image: image.clone(),
                    bytes,
                };
                let eligible =
                    |key: &K, used| key != &job.key && now.saturating_sub(used) >= RECENT;
                let budget = budget as u128;
                if self.held > budget && !self.evict_one(self.held - budget, eligible) {
                    self.evict(budget, eligible);
                }
                ImageOutcome::Ready { image, wait }
            }
            Err(message) => {
                self.oldest_failure = Some(self.oldest_failure.map_or(now, |at| at.min(now)));
                entry.phase = Phase::Failed {
                    message: message.clone(),
                    at: now,
                };
                ImageOutcome::Failed(message)
            }
        };
        Some((waiters, outcome))
    }

    pub(super) fn invalidate(&mut self, matches: impl Fn(&K) -> bool) -> Vec<Notify<T>> {
        let mut waiters = Vec::new();
        self.jobs.retain(|job| !matches(&job.key));
        self.entries.retain(|key, entry| {
            if !matches(key) {
                return true;
            }
            match &entry.phase {
                Phase::Ready { bytes, .. } => self.held -= *bytes as u128,
                Phase::Loading { in_flight, .. } => in_flight.cancel(),
                Phase::Failed { .. } => {}
            }
            waiters.append(&mut entry.waiters);
            false
        });
        waiters
    }

    pub fn drop_memory(&mut self) {
        self.evict(self.held / 4, |_, _| true);
    }

    fn evict_one(&mut self, excess: u128, eligible: impl Fn(&K, Duration) -> bool) -> bool {
        let oldest = self
            .entries
            .iter()
            .filter_map(|(key, entry)| {
                if let Phase::Ready { bytes, .. } = entry.phase
                    && eligible(key, entry.used)
                {
                    Some((entry.used, key, bytes as u128))
                } else {
                    None
                }
            })
            .min_by_key(|(used, _, _)| *used);
        let Some((_, key, bytes)) = oldest else {
            return true;
        };
        if bytes < excess {
            return false;
        }
        let key = key.clone();
        self.entries.remove(&key);
        self.held -= bytes;
        true
    }

    fn evict(&mut self, budget: u128, eligible: impl Fn(&K, Duration) -> bool) {
        if self.held <= budget {
            return;
        }
        let mut eligible: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(key, e)| {
                if let Phase::Ready { bytes, .. } = e.phase
                    && eligible(key, e.used)
                {
                    Some((e.used, key, bytes))
                } else {
                    None
                }
            })
            .collect();
        eligible.sort_by_key(|(used, _, _)| *used);
        let mut remaining = self.held;
        let mut victims = Vec::new();
        for (_, key, bytes) in eligible {
            victims.push(key.clone());
            remaining -= bytes as u128;
            if remaining <= budget {
                break;
            }
        }
        for key in victims {
            self.entries.remove(&key);
        }
        self.held = remaining;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_arrival_evicts_multiple_older_images_without_dropping_newer_ones() {
        let mut queue = Queue::<usize, ()>::default();
        let load = |queue: &mut Queue<usize, ()>, key, now, bytes, budget| {
            queue.subscribe(key, false, now, Box::new(|_| ()));
            let Some(Work::Load(job)) = queue.next(now) else {
                panic!("new request was not scheduled");
            };
            queue
                .finish(job, Ok((Arc::new(()), bytes)), now, budget)
                .unwrap();
        };
        for key in 0..4 {
            load(&mut queue, key, Duration::from_secs(key as u64), 8, 32);
        }
        load(&mut queue, 4, Duration::from_secs(10), 16, 32);
        assert_eq!(queue.held, 32);
        assert!(!queue.entries.contains_key(&0));
        assert!(!queue.entries.contains_key(&1));
        assert!((2..=4).all(|key| queue.entries.contains_key(&key)));
    }

    #[test]
    fn large_queue_sweeps_failed_entries_only_after_their_cooldown() {
        let mut queue = Queue::<usize, ()>::default();
        for (key, at) in [(0, Duration::ZERO), (1, Duration::from_secs(2))] {
            queue.subscribe(key, false, at, Box::new(|_| ()));
            let Some(Work::Load(job)) = queue.next(at) else {
                panic!("new request was not scheduled");
            };
            queue.finish(job, Err("offline".into()), at, 64).unwrap();
        }

        let before_expiry = RETRY - Duration::from_millis(1);
        for key in 2..2050 {
            queue.subscribe(key, false, before_expiry, Box::new(|_| ()));
        }
        assert_eq!(queue.oldest_failure, Some(Duration::ZERO));
        assert!(queue.entries.contains_key(&0));
        assert!(queue.entries.contains_key(&1));

        queue.subscribe(2050, false, RETRY, Box::new(|_| ()));
        assert!(!queue.entries.contains_key(&0));
        assert!(queue.entries.contains_key(&1));
        assert_eq!(queue.oldest_failure, Some(Duration::from_secs(2)));

        queue.subscribe(
            2051,
            false,
            RETRY + Duration::from_secs(2),
            Box::new(|_| ()),
        );
        assert!(!queue.entries.contains_key(&1));
        assert!(queue.entries.contains_key(&2));
        assert_eq!(queue.oldest_failure, None);
    }
}
