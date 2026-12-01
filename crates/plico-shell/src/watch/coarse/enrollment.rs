use super::{Coarse, Scanner, WatchError};
use crate::watch::paths::{Id, directory, identity, ordinary};
use cap_primitives::fs::{Metadata, open_dir_nofollow, read_base_dir};
use std::collections::HashSet;
use std::path::Path;

impl Coarse {
    pub fn enroll(&mut self, scanner: &mut Scanner) -> Result<(), WatchError> {
        if self.limit == 0 {
            return Err(WatchError::Limit);
        }
        if self.subtree {
            if !scanner.enrolled.contains_key(&scanner.target.base) {
                scanner
                    .native
                    .watch(&scanner.target.base, notify::RecursiveMode::Recursive)?;
                scanner
                    .enrolled
                    .insert(scanner.target.base.clone(), scanner.target.id);
            }
            return Ok(());
        }
        scanner.enroll(scanner.target.base.clone(), scanner.target.id)?;
        if scanner.target.file.is_none() && scanner.target.recursive {
            self.refresh(scanner, ".", true)?;
        }
        Ok(())
    }

    /// List just this directory and newly discovered subtrees. Entries that
    /// are files never acquire snapshot records or require metadata reads.
    pub(super) fn refresh(
        &mut self,
        scanner: &mut Scanner,
        start: &str,
        all: bool,
    ) -> Result<(), WatchError> {
        let absolute = if start == "." {
            scanner.target.base.clone()
        } else {
            scanner.target.base.join(start)
        };
        if !scanner.enrolled.contains_key(&absolute) {
            return Ok(());
        }
        let mut stack = vec![(start.to_owned(), absolute)];
        while let Some((rel, path)) = stack.pop() {
            let dir = match directory(&path) {
                Ok(dir) if identity(&Metadata::from_file(&dir)?)? == scanner.enrolled[&path] => dir,
                Ok(_) | Err(WatchError::NotFound | WatchError::Denied) => continue,
                Err(e) => return Err(e),
            };
            let mut children = Vec::new();
            for entry in read_base_dir(&dir)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let name = name.to_str().ok_or(WatchError::PathEncoding)?;
                let key = if rel == "." {
                    name.to_owned()
                } else {
                    format!("{rel}/{name}")
                };
                if scanner.ignored(&key, true) {
                    continue;
                }
                let sub = match open_dir_nofollow(&dir, Path::new(name)) {
                    Ok(sub) => sub,
                    Err(err)
                        if matches!(
                            err.kind(),
                            std::io::ErrorKind::NotFound
                                | std::io::ErrorKind::PermissionDenied
                                | std::io::ErrorKind::NotADirectory
                        ) =>
                    {
                        continue;
                    }
                    Err(_)
                        if cap_primitives::fs::stat(
                            &dir,
                            Path::new(name),
                            cap_primitives::fs::FollowSymlinks::No,
                        )
                        .is_ok_and(|meta| !meta.is_dir() || !ordinary(&meta)) =>
                    {
                        continue;
                    }
                    Err(err) => return Err(err.into()),
                };
                let info = Metadata::from_file(&sub)?;
                if ordinary(&info) {
                    children.push((key, path.join(name), identity(&info)?));
                    if children.len() >= self.limit {
                        return Err(WatchError::Limit);
                    }
                }
            }
            let live: HashSet<_> = children
                .iter()
                .map(|(_, path, id)| (path.clone(), *id))
                .collect();
            let mut stale: Vec<_> = self
                .children
                .remove(&path)
                .unwrap_or_default()
                .into_iter()
                .filter(|p| {
                    scanner
                        .enrolled
                        .get(p)
                        .is_some_and(|id| !live.contains(&(p.clone(), *id)))
                })
                .collect();
            while let Some(gone) = stale.pop() {
                if let Some(descendants) = self.children.remove(&gone) {
                    stale.extend(descendants);
                }
                scanner.enrolled.remove(&gone);
                let _ = scanner.native.unwatch(&gone);
            }
            let registered = self.children.entry(path.clone()).or_default();
            for (key, path, id) in children {
                let known = scanner.enrolled.get(&path) == Some(&id);
                if known && !all {
                    registered.push(path);
                    continue;
                }
                if !known && scanner.enrolled.len() >= self.limit {
                    return Err(WatchError::Limit);
                }
                if !known {
                    // The backend registers by path; verify the identity after
                    // enrollment too, before accepting notices for that path.
                    let enrolled = scanner.enroll(path.clone(), id);
                    if !matches_id(&path, id)? {
                        scanner.enrolled.remove(&path);
                        let _ = scanner.native.unwatch(&path);
                        continue;
                    }
                    enrolled?;
                }
                registered.push(path.clone());
                stack.push((key, path));
            }
        }
        Ok(())
    }
}

fn matches_id(path: &Path, expected: Id) -> Result<bool, WatchError> {
    match directory(path) {
        Ok(dir) => Ok(identity(&Metadata::from_file(&dir)?)? == expected),
        Err(WatchError::Denied | WatchError::NotFound) => Ok(false),
        Err(e) => Err(e),
    }
}
