use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::File;
use std::ops::Bound::{Excluded, Included, Unbounded};
use std::path::Path;

use cap_primitives::fs::{FollowSymlinks, Metadata, open_dir_nofollow, read_base_dir, stat};
use notify::Watcher;

use super::{Entry, Scanner, Snapshot, changes};
use crate::watch::paths::{identity, ordinary};
use crate::watch::{Change, WatchError};

/// Only entries touched in this batch participate in rename pairing and diffs.
struct Journal<'a> {
    writes: &'a HashSet<String>,
    before: Snapshot,
    touched: BTreeSet<String>,
    list: BTreeSet<String>,
}
impl Journal<'_> {
    fn touch(&mut self, path: &str, entries: &Snapshot) {
        if self.touched.insert(path.into())
            && let Some(old) = entries.get(path)
        {
            self.before.insert(path.to_owned(), old.clone());
        }
    }
}

fn child_path(parent: &str, name: &str) -> String {
    if parent == "." {
        name.into()
    } else {
        format!("{parent}/{name}")
    }
}

// Enumerate direct child keys without walking known descendants. Once a
// grandchild is reached, seek beyond the entire child/ prefix ('/' + 1 = '0').
fn children(entries: &Snapshot, parent: &str) -> BTreeSet<String> {
    let prefix = if parent == "." {
        String::new()
    } else {
        format!("{parent}/")
    };
    let mut bound = Included(prefix.clone());
    let mut result = BTreeSet::new();
    while let Some((path, _)) = entries.range((bound, Unbounded)).next() {
        let Some(suffix) = path.strip_prefix(&prefix) else {
            break;
        };
        if let Some((child, _)) = suffix.split_once('/') {
            bound = Included(format!("{prefix}{child}0"));
        } else {
            if path != "." {
                result.insert(suffix.to_owned());
            }
            bound = Excluded(path.clone());
        }
    }
    result
}

enum Notice {
    Named,
    Directory,
    Listing,
}

enum Opened {
    Known(File),
    Outside,
    Stale(String),
}
impl Scanner {
    // A notification is only a hint. Walk previously enrolled directories
    // from the pinned root handle and verify each identity; never traverse
    // an ignored, unenrolled or substituted ancestor.
    fn known_dir(&self, entries: &Snapshot, path: &str) -> Result<Opened, WatchError> {
        let mut dir = self.target.dir.try_clone()?;
        if path == "." {
            return Ok(Opened::Known(dir));
        }
        if !self.target.recursive {
            return Ok(Opened::Outside);
        }
        let mut at = String::new();
        for name in path.split('/') {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(name);
            let Some(entry) = entries.get(&at) else {
                return Ok(Opened::Stale(at));
            };
            if !entry.directory {
                return Ok(Opened::Outside);
            }
            let info = match stat(&dir, Path::new(name), FollowSymlinks::No) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Opened::Stale(at)),
                result => result?,
            };
            if !ordinary(&info) || !info.is_dir() || identity(&info)? != entry.id {
                return Ok(Opened::Stale(at));
            }
            dir = match open_dir_nofollow(&dir, Path::new(name)) {
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    return Ok(Opened::Stale(at));
                }
                result => result?,
            };
            if identity(&Metadata::from_file(&dir)?)? != entry.id {
                return Ok(Opened::Stale(at));
            }
        }
        Ok(Opened::Known(dir))
    }

    pub(in crate::watch) fn incremental(
        &mut self,
        entries: &mut Snapshot,
        paths: BTreeMap<String, bool>,
        writes: &HashSet<String>,
    ) -> Result<Vec<Change>, WatchError> {
        let mut journal = Journal {
            writes,
            before: Snapshot::new(),
            touched: BTreeSet::new(),
            list: BTreeSet::new(),
        };
        for (path, list) in paths {
            self.named(entries, &mut journal, &path, list)?;
        }
        // Newly discovered/replaced directories are enrolled before listing,
        // so events racing with discovery are queued for the next update.
        while let Some(at) = journal.list.pop_first() {
            match self.known_dir(entries, &at)? {
                Opened::Known(dir) => {
                    let absolute = if at == "." {
                        self.target.base.clone()
                    } else {
                        self.target.base.join(&at)
                    };
                    let id = identity(&Metadata::from_file(&dir)?)?;
                    match self.enroll(absolute, id) {
                        Err(WatchError::NotFound) if at != "." => {
                            self.named(entries, &mut journal, &at, false)?;
                            continue;
                        }
                        result => result?,
                    }
                    let mut missing = children(entries, &at);
                    for child in read_base_dir(&dir)? {
                        let name = child?.file_name();
                        let name = name.to_str().ok_or(WatchError::PathEncoding)?;
                        missing.remove(name);
                        self.refresh(entries, &mut journal, &dir, &at, name, Notice::Listing)?;
                    }
                    for name in missing {
                        self.remove(entries, &mut journal, &child_path(&at, &name));
                    }
                }
                Opened::Stale(path) => self.named(entries, &mut journal, &path, false)?,
                Opened::Outside => (),
            }
        }
        if entries.len() > self.limit {
            return Err(WatchError::Limit);
        }
        let after = journal
            .touched
            .into_iter()
            .filter_map(|p| entries.get(&p).cloned().map(|e| (p, e)))
            .collect();
        Ok(changes(&journal.before, &after, writes))
    }

    fn named(
        &mut self,
        entries: &mut Snapshot,
        journal: &mut Journal,
        mut path: &str,
        list: bool,
    ) -> Result<(), WatchError> {
        loop {
            if path == "." {
                journal.list.insert(".".into());
                return Ok(());
            }
            let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
            match self.known_dir(entries, parent)? {
                Opened::Known(dir) => {
                    return self.refresh(
                        entries,
                        journal,
                        &dir,
                        parent,
                        name,
                        if list {
                            Notice::Directory
                        } else {
                            Notice::Named
                        },
                    );
                }
                Opened::Outside => return Ok(()),
                Opened::Stale(ancestor) => {
                    path = &path[..ancestor.len()];
                }
            }
        }
    }

    fn refresh(
        &mut self,
        entries: &mut Snapshot,
        journal: &mut Journal,
        dir: &File,
        parent: &str,
        name: &str,
        notice: Notice,
    ) -> Result<(), WatchError> {
        let path = child_path(parent, name);
        let info = match stat(dir, Path::new(name), FollowSymlinks::No) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !matches!(notice, Notice::Listing) && entries.contains_key(&path) {
                    journal.list.insert(parent.into());
                }
                self.remove(entries, journal, &path);
                return Ok(());
            }
            result => result?,
        };
        if self.ignored(&path, ordinary(&info) && info.is_dir()) {
            self.remove(entries, journal, &path);
            return Ok(());
        }
        let entry = Entry::new(&info)?;
        let old = entries.get(&path);
        let same = old.is_some_and(|prev| prev.id == entry.id && prev.directory == entry.directory);
        if old == Some(&entry)
            && !journal.writes.contains(&path)
            && !(matches!(notice, Notice::Directory) && entry.directory)
        {
            return Ok(());
        }
        let listable = self.target.recursive && ordinary(&info) && entry.directory;
        if !same && old.is_some_and(|e| e.directory) {
            self.remove(entries, journal, &path);
        }
        journal.touch(&path, entries);
        if !matches!(notice, Notice::Listing) && !same {
            journal.list.insert(parent.into());
        }
        if listable && (!same || matches!(notice, Notice::Directory)) {
            journal.list.insert(path.clone());
        }
        entries.insert(path, entry);
        // Renames can temporarily introduce a second set of paths for one
        // tree. Allow the old set to be reconciled before enforcing the limit.
        if entries.len() > self.limit.saturating_mul(2) {
            return Err(WatchError::Limit);
        }
        Ok(())
    }

    fn remove(&mut self, entries: &mut Snapshot, journal: &mut Journal, path: &str) {
        let Some(entry) = entries.get(path) else {
            return;
        };
        let mut paths = vec![path.to_owned()];
        if entry.directory {
            let prefix = format!("{path}/");
            paths.extend(
                entries
                    .range(prefix.clone()..)
                    .take_while(|(p, _)| p.starts_with(&prefix))
                    .map(|(p, _)| p.clone()),
            );
        }
        for p in paths {
            journal.touch(&p, entries);
            if entries.remove(&p).is_some_and(|entry| entry.directory) {
                journal.list.remove(&p);
                let absolute = self.target.base.join(p);
                if self.enrolled.remove(&absolute).is_some() {
                    let _ = self.native.unwatch(&absolute);
                }
            }
        }
    }
}
