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
enum Queued<K> {
    Visible(Job<K>),
    Preload(Box<Preload>),
}
pub(super) enum Work<K, T> {
    Preload(Box<Preload>),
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
    jobs: Vec<Queued<K>>,
    pub running: usize,
    generation: u64,
    held: u128,
}

impl<K, T> Default for Queue<K, T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            jobs: Vec::new(),
            running: 0,
            generation: 0,
            held: 0,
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
        if self.entries.len() > 2048 {
            self.entries.retain(
                |_, e| !matches!(&e.phase,Phase::Failed{at,..} if now.saturating_sub(*at)>=RETRY),
            );
        }
        self.generation += 1;
        let generation = self.generation;
        let in_flight = InFlight::default();
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.waiters.push(notify);
            if matches!(&entry.phase,Phase::Loading {refresh:forced,..} if *forced || !refresh) {
                return false;
            }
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
        self.jobs.push(Queued::Visible(Job {
            key,
            refresh,
            generation,
            in_flight,
        }));
        true
    }

    pub(super) fn preload(&mut self, job: Preload) {
        self.jobs.push(Queued::Preload(Box::new(job)));
    }

    pub fn next(&mut self, now: Duration) -> Option<Work<K, T>> {
        while let Some(item) = self.jobs.pop() {
            let job = match item {
                Queued::Visible(job) => job,
                Queued::Preload(job) => return Some(Work::Preload(job)),
            };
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
        None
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
                self.evict(budget as u128, |key, used| {
                    key != &job.key && now.saturating_sub(used) >= RECENT
                });
                ImageOutcome::Ready { image, wait }
            }
            Err(message) => {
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
        self.jobs
            .retain(|work| !matches!(work, Queued::Visible(job) if matches(&job.key)));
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
                    Some((e.used, key.clone(), bytes))
                } else {
                    None
                }
            })
            .collect();
        eligible.sort_by_key(|(used, _, _)| *used);
        for (_, key, bytes) in eligible {
            self.entries.remove(&key);
            self.held -= bytes as u128;
            if self.held <= budget {
                break;
            }
        }
    }
}
