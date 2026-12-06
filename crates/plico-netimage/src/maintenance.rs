use crate::{NetImageCache, disk};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
};

pub(super) type Gate = Mutex<()>;
#[derive(Default)]
pub(super) struct Loads {
    active: Mutex<ActiveLoads>,
}

#[derive(Default)]
struct ActiveLoads {
    gates: HashMap<String, Weak<Gate>>,
    next_sweep: usize,
}

// Handles for the same on-disk directory coordinate publication and removal.
pub(super) fn shared_loads(directory: Option<&Path>) -> Arc<Loads> {
    static DIRECTORIES: OnceLock<Mutex<HashMap<PathBuf, Weak<Loads>>>> = OnceLock::new();
    let Some(dir) = directory else {
        return Arc::default();
    };
    let dir = dir
        .canonicalize()
        .or_else(|_| std::path::absolute(dir))
        .unwrap_or_else(|_| dir.to_path_buf());
    let mut dirs = DIRECTORIES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(active) = dirs.get(&dir).and_then(Weak::upgrade) {
        return active;
    }
    dirs.retain(|_, value| value.strong_count() > 0);
    let active = Arc::default();
    dirs.insert(dir, Arc::downgrade(&active));
    active
}

impl Loads {
    pub(super) fn gate(&self, url: &str) -> Arc<Gate> {
        match self.reserve(url) {
            Ok(new) | Err(new) => new,
        }
    }

    /// Return a new reservation, or the one an existing load is already using.
    pub(super) fn reserve(&self, url: &str) -> Result<Arc<Gate>, Arc<Gate>> {
        let mut loads = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(active) = loads.gates.get(url).and_then(Weak::upgrade) {
            return Err(active);
        }
        if loads.gates.len() >= loads.next_sweep {
            loads.gates.retain(|_, gate| gate.strong_count() > 0);
            let live = loads.gates.len();
            // Sweep small maps eagerly. A burst of live reservations earns
            // room to grow so queuing each image doesn't visit every other one.
            loads.next_sweep = if live < 32 {
                live
            } else {
                live.saturating_mul(2)
            };
        }
        let gate = Arc::new(Mutex::new(()));
        loads.gates.insert(url.to_owned(), Arc::downgrade(&gate));
        Ok(gate)
    }

    pub(super) fn current(&self, url: &str, gate: &Arc<Gate>) -> bool {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .gates
            .get(url)
            .is_some_and(|current| current.ptr_eq(&Arc::downgrade(gate)))
    }

    pub(super) fn place(
        &self,
        url: &str,
        gate: &Arc<Gate>,
        context: crate::ImageLoadContext<'_>,
        write: impl FnOnce(),
    ) {
        let loads = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if !context.cancelled()
            && loads
                .gates
                .get(url)
                .is_some_and(|current| current.ptr_eq(&Arc::downgrade(gate)))
        {
            write();
        }
    }
}

impl NetImageCache {
    /// Remove this URL. Earlier in-process requests can finish for their callers,
    /// but cannot publish their result or remove a newer entry.
    pub fn forget(&self, url: &str) -> io::Result<()> {
        let mut loads = self.loads.active.lock().unwrap_or_else(|e| e.into_inner());
        loads.gates.remove(url);
        if let Some(dir) = &self.directory {
            remove(&disk::path(dir, url))?;
        }
        Ok(())
    }

    /// Remove all entries and invalidate all in-process writes already in flight.
    pub fn clear(&self) -> io::Result<()> {
        let mut loads = self.loads.active.lock().unwrap_or_else(|e| e.into_inner());
        *loads = ActiveLoads::default();
        if let Some(dir) = &self.directory {
            let entries = match fs::read_dir(dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
                other => other?,
            };
            for entry in entries {
                let entry = entry?;
                let path = entry.path();
                if disk::is_record(&path) && entry.file_type()?.is_file() {
                    remove(&path)?;
                }
            }
        }
        Ok(())
    }
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservation_sweeps_reclaim_expired_gates_and_preserve_live_ones() {
        let loads = Loads::default();
        let live: Vec<_> = (0..40)
            .map(|index| {
                let url = format!("live/{index}");
                let gate = loads.reserve(&url).unwrap();
                (url, gate)
            })
            .collect();

        for index in 0..600 {
            let url = format!("expired/{index}");
            drop(loads.reserve(&url).unwrap());
        }
        assert!(loads.active.lock().unwrap().gates.len() <= live.len() * 2);
        for (url, owner) in live {
            assert!(Arc::ptr_eq(&owner, &loads.reserve(&url).unwrap_err()));
        }
    }

    #[test]
    fn invalidation_discards_staged_records_before_publication() {
        for clear in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let cache = NetImageCache::new(Some(directory.path().to_owned()));
            let url = "https://example.invalid/cover";
            let path = disk::path(directory.path(), url);
            let obsolete = cache.loads.gate(url);
            let context = crate::ImageLoadContext::default();
            let stage = |bytes| {
                disk::StagedRecord::prepare(&path, &crate::Metadata::default(), bytes, 4096)
                    .unwrap()
                    .unwrap()
            };
            let staged = stage(b"obsolete");
            if clear {
                cache.clear().unwrap();
            } else {
                cache.forget(url).unwrap();
            }

            let current = cache.loads.gate(url);
            cache.loads.place(url, &current, context, || {
                assert!(stage(b"current").publish(&path, 4096).unwrap());
            });
            cache.loads.place(url, &obsolete, context, || {
                staged.publish(&path, 4096).unwrap();
            });

            let (_, bytes) = disk::read(&path, 4096).unwrap();
            assert_eq!(bytes, b"current");
            assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        }
    }
}
