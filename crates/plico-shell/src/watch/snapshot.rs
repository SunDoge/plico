mod incremental;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use cap_primitives::fs::{FollowSymlinks, Metadata, open_dir_nofollow, read_base_dir, stat};
use notify::{RecursiveMode, Watcher};

use super::paths::{Id, Target, identity, ordinary};
use super::{Change, Operation, WatchError};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Entry {
    id: Id,
    directory: bool,
    len: u64,
    mtime: SystemTime,
}
impl Entry {
    fn new(info: &Metadata) -> Result<Self, WatchError> {
        Ok(Self {
            id: identity(info)?,
            directory: info.is_dir(),
            len: info.len(),
            mtime: info.modified()?.into_std(),
        })
    }
    fn change(&self, path: &str, operation: Operation) -> Change {
        Change {
            path: path.into(),
            is_dir: self.directory,
            operation,
        }
    }
}
pub(super) type Snapshot = BTreeMap<String, Entry>;

pub(super) struct Scanner {
    pub target: Target,
    pub native: Box<dyn Watcher + Send>,
    pub(super) enrolled: HashMap<PathBuf, Id>,
    limit: usize,
}
impl Scanner {
    pub fn new(target: Target, native: impl Watcher + Send + 'static, limit: usize) -> Self {
        Self {
            target,
            native: Box::new(native),
            enrolled: HashMap::new(),
            limit,
        }
    }
    pub(super) fn enroll(&mut self, path: PathBuf, id: Id) -> Result<(), WatchError> {
        if self.enrolled.get(&path) != Some(&id) {
            if self.enrolled.contains_key(&path) {
                let _ = self.native.unwatch(&path);
            }
            self.native.watch(&path, RecursiveMode::NonRecursive)?;
            self.enrolled.insert(path, id);
        }
        Ok(())
    }
    pub fn scan(&mut self) -> Result<Snapshot, WatchError> {
        let mut entries = Snapshot::new();
        let dir = self.target.dir.try_clone()?;
        self.enroll(self.target.base.clone(), self.target.id)?;
        if let Some(file) = &self.target.file {
            match stat(&dir, Path::new(file), FollowSymlinks::No) {
                Ok(info) if ordinary(&info) && !info.is_dir() => {
                    entries.insert(".".into(), Entry::new(&info)?);
                }
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        } else {
            entries.insert(".".into(), Entry::new(&Metadata::from_file(&dir)?)?);
            let mut wanted = HashSet::from([self.target.base.clone()]);
            self.visit(dir, &mut entries, &mut wanted)?;
            self.enrolled.retain(|path, _| {
                if wanted.contains(path) {
                    true
                } else {
                    let _ = self.native.unwatch(path);
                    false
                }
            });
        }
        if entries.len() > self.limit {
            return Err(WatchError::Limit);
        }
        Ok(entries)
    }
    pub(super) fn ignored(&self, path: &str, is_dir: bool) -> bool {
        self.target.ignore.as_ref().is_some_and(|ignore| {
            if self.target.prefix == "." {
                ignore(path, is_dir)
            } else {
                ignore(&format!("{}/{}", self.target.prefix, path), is_dir)
            }
        })
    }
    fn visit(
        &mut self,
        root: File,
        entries: &mut Snapshot,
        wanted: &mut HashSet<PathBuf>,
    ) -> Result<(), WatchError> {
        let iterator = read_base_dir(&root)?;
        let mut stack = vec![(root, String::from("."), iterator)];
        while let Some((dir, at, iter)) = stack.last_mut() {
            let Some(entry) = iter.next() else {
                stack.pop();
                continue;
            };
            let name = entry?.file_name();
            let name = name.to_str().ok_or(WatchError::PathEncoding)?;
            let rel = if at == "." {
                name.to_owned()
            } else {
                format!("{at}/{name}")
            };
            let local = Path::new(name);
            let info = match stat(dir, local, FollowSymlinks::No) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                result => result?,
            };
            let is_dir = ordinary(&info) && info.is_dir();
            if self.ignored(&rel, is_dir) {
                continue;
            }
            if entries.len() >= self.limit {
                return Err(WatchError::Limit);
            }
            let item = Entry::new(&info)?;
            let id = item.id;
            entries.insert(rel.clone(), item);
            if is_dir && self.target.recursive {
                let sub = match open_dir_nofollow(dir, local) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    result => result?,
                };
                if identity(&Metadata::from_file(&sub)?)? != id {
                    continue;
                }
                let absolute = self.target.base.join(&rel);
                wanted.insert(absolute.clone());
                match self.enroll(absolute, id) {
                    Err(WatchError::NotFound) => continue,
                    result => result?,
                }
                let iterator = read_base_dir(&sub)?;
                stack.push((sub, rel, iterator));
            }
        }
        Ok(())
    }
}

pub(super) fn changes(
    before: &Snapshot,
    after: &Snapshot,
    writes: &HashSet<String>,
) -> Vec<Change> {
    let mut events = Vec::new();
    let mut added: HashMap<(Id, bool), Vec<&str>> = HashMap::new();
    let mut removed: HashMap<(Id, bool), usize> = HashMap::new();
    for (path, entry) in after {
        if !before.contains_key(path) {
            added
                .entry((entry.id, entry.directory))
                .or_default()
                .push(path);
        }
    }
    for (path, entry) in before {
        if !after.contains_key(path) {
            *removed.entry((entry.id, entry.directory)).or_default() += 1;
        }
    }
    let mut paired = HashSet::new();
    let mut moved_dirs = BTreeMap::<&str, &str>::new();
    for (path, old) in before {
        match after.get(path) {
            Some(new) if old.directory != new.directory || old.directory && old.id != new.id => {
                events.push(old.change(path, Operation::Remove));
                events.push(new.change(path, Operation::Create));
            }
            Some(new) if !new.directory && (new != old || writes.contains(path)) => {
                events.push(new.change(path, Operation::Write))
            }
            Some(_) => (),
            None => {
                let key = (old.id, old.directory);
                if let Some(&[dest]) = added.get(&key).map(Vec::as_slice)
                    && removed.get(&key) == Some(&1)
                {
                    let covered = path.match_indices('/').any(|(i, _)| {
                        moved_dirs
                            .get(&path[..i])
                            .is_some_and(|p| dest.strip_prefix(*p) == Some(&path[i..]))
                    });
                    if !covered {
                        events.push(old.change(dest, Operation::Rename(path.clone())));
                    }
                    if old.directory {
                        moved_dirs.insert(path, dest);
                    } else if after[dest] != *old || writes.contains(path) || writes.contains(dest)
                    {
                        events.push(old.change(dest, Operation::Write));
                    }
                    paired.insert(dest);
                } else {
                    events.push(old.change(path, Operation::Remove));
                }
            }
        }
    }
    for (path, new) in after {
        if !before.contains_key(path) && !paired.contains(path.as_str()) {
            events.push(new.change(path, Operation::Create));
        }
    }
    events.sort_by(|a, b| a.path.cmp(&b.path));
    events
}
