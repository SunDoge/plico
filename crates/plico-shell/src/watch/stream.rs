use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cap_primitives::fs::Metadata;
use notify::event::ModifyKind;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::paths::{Target, directory, identity};
use super::snapshot::{Scanner, Snapshot, changes};
use super::{Change, Operation, Quota, WatchError};

type Batch = Result<Vec<Change>, WatchError>;

/// An independent, bounded stream. Iterate on a host worker, or use
/// [`Self::try_recv`] for a nonblocking read. Close or drop it to unsubscribe.
pub struct Subscription {
    batches: Option<Receiver<Batch>>,
    dirty: SyncSender<()>,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Subscription {
    pub(super) fn start(
        target: Target,
        quiet: Duration,
        limit: usize,
        quota: Quota,
    ) -> Result<Self, WatchError> {
        let (dirty, notices) = mpsc::sync_channel(1);
        let signal = dirty.clone();
        let pending = Arc::new(Mutex::new(Pending::default()));
        let ingress = pending.clone();
        let base = target.base.clone();
        let scope = target
            .file
            .as_ref()
            .map_or_else(|| base.clone(), |name| base.join(name));
        let mut native = RecommendedWatcher::new(
            move |result: notify::Result<Event>| {
                match result {
                    Ok(event) => {
                        if !event.need_rescan()
                            && (matches!(event.kind, EventKind::Access(_))
                                || !event.paths.is_empty()
                                    && !event
                                        .paths
                                        .iter()
                                        .any(|p| p.starts_with(&scope) || scope.starts_with(p)))
                        {
                            return;
                        }
                        if matches!(event.kind, EventKind::Modify(ModifyKind::Data(_))) {
                            let mut state = ingress.lock().unwrap();
                            for path in event.paths {
                                if state.writes.len() >= limit {
                                    break;
                                }
                                if path.starts_with(&scope) {
                                    state.writes.insert(path);
                                }
                            }
                        }
                    }
                    Err(e) => ingress.lock().unwrap().failure = Some(e.into()),
                }
                let _ = signal.try_send(());
            },
            Config::default().with_follow_symlinks(false),
        )?;
        if let Some(parent) = target.base.parent() {
            native.watch(parent, RecursiveMode::NonRecursive)?;
        }
        let mut scanner = Scanner::new(target, native, limit);
        let initial = scanner.scan()?;
        if !present(&scanner)? {
            return Err(WatchError::Io);
        }
        let (sender, batches) = mpsc::sync_channel(1);
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let worker = thread::Builder::new()
            .name("plico-watch".into())
            .spawn(move || {
                let _quota = quota;
                let mut before = initial;
                while notices.recv().is_ok() {
                    let max_delay = quiet.max(Duration::from_millis(500));
                    let start = Instant::now();
                    while !stop.load(Ordering::Acquire) {
                        let remaining = max_delay.saturating_sub(start.elapsed()).min(quiet);
                        if remaining.is_zero() || notices.recv_timeout(remaining).is_err() {
                            break;
                        }
                    }
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    match update(&mut scanner, &mut before, &pending) {
                        Ok((batch, done)) => {
                            if !batch.is_empty() && sender.send(Ok(batch)).is_err() {
                                break;
                            }
                            if done {
                                break;
                            }
                        }
                        Err(e) => {
                            let _ = sender.send(Err(e));
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            batches: Some(batches),
            dirty,
            stopped,
            worker: Some(worker),
        })
    }

    /// Receive a ready batch, distinguishing an empty queue from a closed watch.
    pub fn try_recv(&self) -> Result<Result<Vec<Change>, WatchError>, mpsc::TryRecvError> {
        self.batches
            .as_ref()
            .ok_or(mpsc::TryRecvError::Disconnected)?
            .try_recv()
    }

    /// Stop the worker, discard pending batches and release its watch quota.
    /// Calling this more than once is harmless.
    pub fn close(&mut self) {
        self.batches.take();
        self.stopped.store(true, Ordering::Release);
        let _ = self.dirty.try_send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
impl Iterator for Subscription {
    type Item = Batch;
    fn next(&mut self) -> Option<Batch> {
        self.batches.as_ref()?.recv().ok()
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.close();
    }
}

fn present(scanner: &Scanner) -> Result<bool, WatchError> {
    match directory(&scanner.target.base) {
        Ok(dir) => Ok(identity(&Metadata::from_file(&dir)?)? == scanner.target.id),
        Err(WatchError::Denied | WatchError::NotFound) => Ok(false),
        Err(e) => Err(e),
    }
}

#[derive(Default)]
struct Pending {
    failure: Option<WatchError>,
    writes: HashSet<PathBuf>,
}

fn update(
    scanner: &mut Scanner,
    before: &mut Snapshot,
    pending: &Mutex<Pending>,
) -> Result<(Vec<Change>, bool), WatchError> {
    if !present(scanner)? {
        return Ok((
            before
                .contains_key(".")
                .then(|| Change {
                    path: ".".into(),
                    is_dir: scanner.target.file.is_none(),
                    operation: Operation::Remove,
                })
                .into_iter()
                .collect(),
            true,
        ));
    }
    let pending = std::mem::take(&mut *pending.lock().unwrap());
    if let Some(e) = pending.failure {
        return Err(e);
    }
    let after = scanner.scan()?;
    let writes = pending
        .writes
        .into_iter()
        .filter_map(|p| {
            if scanner.target.file.is_some() {
                return Some(".".to_owned());
            }
            let relative = p.strip_prefix(&scanner.target.base).ok()?;
            relative
                .iter()
                .map(|s| s.to_str())
                .collect::<Option<Vec<_>>>()
                .map(|parts| parts.join("/"))
        })
        .collect();
    let events = changes(before, &after, &writes);
    *before = after;
    Ok((events, false))
}
