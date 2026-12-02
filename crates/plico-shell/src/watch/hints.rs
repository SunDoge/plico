//! Translate notify's absolute-path notices to MyGO's named stat/list hints.
use super::WatchError;
use notify::{
    Event, EventKind,
    event::{CreateKind, ModifyKind, RemoveKind},
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path};

#[derive(Default)]
pub(super) struct Pending {
    pub failure: Option<WatchError>,
    pub full: bool,
    /// True if the backend might only know which directory changed.
    pub paths: BTreeMap<String, bool>,
    pub writes: HashSet<String>,
    pub coarse: bool,
    pub membership: HashSet<String>,
}
impl Pending {
    pub fn notice(&mut self, event: Event, scope: &Path, limit: usize) -> bool {
        if event.need_rescan()
            || event.paths.is_empty() && !matches!(event.kind, EventKind::Access(_))
        {
            self.full = true;
            self.paths.clear();
            return true;
        }
        if matches!(event.kind, EventKind::Access(_)) {
            return false;
        }
        let coarse = matches!(
            event.kind,
            EventKind::Any
                | EventKind::Other
                | EventKind::Modify(ModifyKind::Any | ModifyKind::Other)
        );
        let write = matches!(event.kind, EventKind::Modify(ModifyKind::Data(_)));
        let mut relevant = false;
        for path in event.paths {
            let relative = match path.strip_prefix(scope) {
                Ok(p) => p,
                Err(_) if scope.starts_with(&path) => Path::new(""),
                Err(_) => continue,
            };
            relevant = true;
            if self.full && !write {
                continue;
            }
            let mut key = String::new();
            for component in relative.components() {
                let Component::Normal(name) = component else {
                    self.rescan();
                    return true;
                };
                let Some(name) = name.to_str() else {
                    self.failure = Some(WatchError::PathEncoding);
                    return true;
                };
                if !key.is_empty() {
                    key.push('/');
                }
                key.push_str(name);
            }
            if key.is_empty() {
                key.push('.');
            }
            if self.coarse
                && !self.full
                && matches!(
                    event.kind,
                    EventKind::Create(CreateKind::Folder | CreateKind::Any | CreateKind::Other)
                        | EventKind::Remove(
                            RemoveKind::Folder | RemoveKind::Any | RemoveKind::Other
                        )
                        | EventKind::Modify(ModifyKind::Name(_))
                        | EventKind::Any
                        | EventKind::Other
                        | EventKind::Modify(ModifyKind::Any | ModifyKind::Other)
                )
            {
                self.membership.insert(key.clone());
            }
            if write && !self.coarse {
                self.writes.insert(key.clone());
            }
            if !self.full {
                self.paths
                    .entry(key)
                    .and_modify(|list| *list |= coarse)
                    .or_insert(coarse);
            }
            if self.paths.len() + self.writes.len() > limit {
                self.rescan();
            }
        }
        relevant
    }
    fn rescan(&mut self) {
        self.full = true;
        self.paths.clear();
        self.writes.clear();
        self.membership.clear();
    }
}
