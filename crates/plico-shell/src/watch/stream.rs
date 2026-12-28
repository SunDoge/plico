use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cap_primitives::fs::Metadata;
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

use super::coarse::Coarse;
use super::hints::Pending;
use super::mode::Backend;
use super::paths::{Target, directory, identity};
use super::snapshot::{Scanner, Snapshot, changes};
use super::{Change, Operation, Quota, WatchError, WatchMode};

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
        mode: WatchMode,
    ) -> Result<Self, WatchError> {
        let (dirty, notices) = mpsc::sync_channel(1);
        let signal = dirty.clone();
        let pending = Arc::new(Mutex::new(Pending {
            coarse: mode == WatchMode::HintsOnly,
            ..Pending::default()
        }));
        let ingress = pending.clone();
        let base = target.base.clone();
        let scope = target
            .file
            .as_ref()
            .map_or_else(|| base.clone(), |name| base.join(name));
        let backend = super::mode::backend(mode, || {
            if RecommendedWatcher::kind() == notify::WatcherKind::PollWatcher {
                return Err(WatchError::Unsupported);
            }
            Ok(RecommendedWatcher::new(
                move |result: notify::Result<Event>| {
                    match result {
                        Ok(event) => {
                            if !ingress.lock().unwrap().notice(event, &scope, limit) {
                                return;
                            }
                        }
                        Err(e) => ingress.lock().unwrap().failure = Some(e.into()),
                    }
                    let _ = signal.try_send(());
                },
                Config::default().with_follow_symlinks(false),
            )?)
        })?;
        let (mut scanner, poll) = match backend {
            Backend::Native(mut native) => {
                if let Some(parent) = target.base.parent() {
                    native.watch(parent, RecursiveMode::NonRecursive)?;
                }
                (Scanner::new(target, native, limit), None)
            }
            Backend::Poll(interval) => (
                Scanner::new(target, notify::NullWatcher, limit),
                Some(interval),
            ),
        };
        let subtree = scanner.target.file.is_none()
            && scanner.target.recursive
            && matches!(
                RecommendedWatcher::kind(),
                notify::WatcherKind::Fsevent | notify::WatcherKind::ReadDirectoryChangesWatcher
            );
        let mut coarse = (mode == WatchMode::HintsOnly).then(|| Coarse::new(limit, subtree));
        let initial = if let Some(coarse) = &mut coarse {
            coarse.enroll(&mut scanner)?;
            Snapshot::new()
        } else {
            scanner.scan()?
        };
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
                loop {
                    if let Some(interval) = poll {
                        if notices.recv_timeout(interval).is_ok() || stop.load(Ordering::Acquire) {
                            break;
                        }
                        pending.lock().unwrap().full = true;
                    } else if notices.recv().is_err() {
                        break;
                    }
                    let max_delay = quiet.max(Duration::from_millis(500));
                    let start = Instant::now();
                    while poll.is_none() && !stop.load(Ordering::Acquire) {
                        let remaining = max_delay.saturating_sub(start.elapsed()).min(quiet);
                        if remaining.is_zero() || notices.recv_timeout(remaining).is_err() {
                            break;
                        }
                    }
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let result = if let Some(coarse) = &mut coarse {
                        coarse.update(&mut scanner, &pending)
                    } else {
                        update(&mut scanner, &mut before, &pending)
                    };
                    match result {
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

pub(super) fn present(scanner: &Scanner) -> Result<bool, WatchError> {
    match directory(&scanner.target.base) {
        Ok(dir) => Ok(identity(&Metadata::from_file(&dir)?)? == scanner.target.id),
        Err(WatchError::Denied | WatchError::NotFound) => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn update(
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
    let events = if pending.full || scanner.target.file.is_some() {
        let after = scanner.scan()?;
        let events = changes(before, &after, &pending.writes);
        *before = after;
        events
    } else {
        scanner.incremental(before, pending.paths, &pending.writes)?
    };
    Ok((events, false))
}
