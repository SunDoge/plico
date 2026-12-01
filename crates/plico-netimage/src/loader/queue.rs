use super::{ImageOutcome, Notify, RECENT, RETRY};
use std::{collections::HashMap, hash::Hash, sync::Arc, time::Duration};

pub(super) struct Job<K> {
    pub key: K,
    pub refresh: bool,
    generation: u64,
}
pub(super) enum Work<K, T> {
    Load(Job<K>),
    Abandon(Vec<Notify<T>>),
}
enum Phase<T> {
    Loading { generation: u64, refresh: bool },
    Ready { image: Arc<T>, bytes: usize },
    Failed { message: String, at: Duration },
}
pub(super) struct Entry<T> {
    pub used: Duration,
    phase: Phase<T>,
    waiters: Vec<Notify<T>>,
}
pub(super) struct Queue<K, T> {
    pub entries: HashMap<K, Entry<T>>,
    jobs: Vec<Job<K>>,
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
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.waiters.push(notify);
            if matches!(&entry.phase,Phase::Loading {refresh:forced,..} if *forced || !refresh) {
                return false;
            }
            if let Phase::Ready { bytes, .. } = entry.phase {
                self.held -= bytes as u128;
            }
            entry.phase = Phase::Loading {
                generation,
                refresh,
            };
        } else {
            self.entries.insert(
                key.clone(),
                Entry {
                    used: now,
                    phase: Phase::Loading {
                        generation,
                        refresh,
                    },
                    waiters: vec![notify],
                },
            );
        }
        self.jobs.push(Job {
            key,
            refresh,
            generation,
        });
        true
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
