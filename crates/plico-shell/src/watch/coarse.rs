//! Directory-only enrollment and hint batches (MyGO watch_hints.go).
use super::hints::Pending;
use super::snapshot::Scanner;
use super::{Change, Operation, WatchError};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
mod enrollment;
use std::sync::Mutex;

pub(super) struct Coarse {
    limit: usize,
    subtree: bool,
    children: HashMap<PathBuf, Vec<PathBuf>>,
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(dir, _)| dir)
}

impl Coarse {
    pub fn new(limit: usize, subtree: bool) -> Self {
        Self {
            limit,
            subtree,
            children: HashMap::new(),
        }
    }

    pub fn update(
        &mut self,
        scanner: &mut Scanner,
        ingress: &Mutex<Pending>,
    ) -> Result<(Vec<Change>, bool), WatchError> {
        let is_dir = scanner.target.file.is_none();
        let change = |path: &str, operation| Change {
            path: path.into(),
            is_dir,
            operation,
        };
        if !super::stream::present(scanner)? {
            return Ok((vec![change(".", Operation::Remove)], true));
        }
        let pending = std::mem::replace(
            &mut *ingress.lock().unwrap(),
            Pending {
                coarse: true,
                ..Pending::default()
            },
        );
        if let Some(error) = pending.failure {
            return Err(error);
        }
        if pending.full {
            self.enroll(scanner)?;
            return Ok((vec![change(".", Operation::Hint)], false));
        }
        if !is_dir {
            return Ok((
                (!pending.paths.is_empty())
                    .then(|| change(".", Operation::Hint))
                    .into_iter()
                    .collect(),
                false,
            ));
        }
        let mut hints = BTreeSet::new();
        let mut refresh = BTreeSet::new();
        for (key, unnamed) in pending.paths {
            let absolute = if key == "." {
                scanner.target.base.clone()
            } else {
                scanner.target.base.join(&key)
            };
            let dir = if unnamed && scanner.enrolled.contains_key(&absolute) {
                key.as_str()
            } else {
                parent(&key)
            };
            let scope = if dir == "." {
                scanner.target.base.clone()
            } else {
                scanner.target.base.join(dir)
            };
            if self.subtree {
                let mut at = dir;
                let mut ignored = false;
                while at != "." {
                    if scanner.ignored(at, true) {
                        ignored = true;
                        break;
                    }
                    at = parent(at);
                }
                if !ignored {
                    hints.insert(dir.to_owned());
                }
                continue;
            }
            if !scanner.enrolled.contains_key(&scope) {
                continue;
            }
            hints.insert(dir.to_owned());
            if scanner.target.recursive && pending.membership.contains(&key) {
                refresh.insert(dir.to_owned());
            }
        }
        for dir in refresh {
            self.refresh(scanner, &dir, false)?;
        }
        let batch = hints
            .iter()
            .filter(|path| {
                let mut dir = path.as_str();
                while dir != "." {
                    dir = parent(dir);
                    if hints.contains(dir) {
                        return false;
                    }
                }
                true
            })
            .map(|p| change(p, Operation::Hint))
            .collect();
        Ok((batch, false))
    }
}
