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
    active: Mutex<HashMap<String, Weak<Gate>>>,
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
        if let Some(active) = loads.get(url).and_then(Weak::upgrade) {
            return Err(active);
        }
        loads.retain(|_, gate| gate.strong_count() > 0);
        let gate = Arc::new(Mutex::new(()));
        loads.insert(url.to_owned(), Arc::downgrade(&gate));
        Ok(gate)
    }

    pub(super) fn current(&self, url: &str, gate: &Arc<Gate>) -> bool {
        self.active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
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
        loads.remove(url);
        if let Some(dir) = &self.directory {
            remove(&disk::path(dir, url))?;
        }
        Ok(())
    }

    /// Remove all entries and invalidate all in-process writes already in flight.
    pub fn clear(&self) -> io::Result<()> {
        let mut loads = self.loads.active.lock().unwrap_or_else(|e| e.into_inner());
        loads.clear();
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
