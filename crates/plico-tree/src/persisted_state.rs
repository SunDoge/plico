//! Host-owned checkpoints for named retained values.

mod local;
mod storage;

pub use local::LocalState;
use serde::{Serialize, de::DeserializeOwned};
pub(crate) use storage::StateStorage;
pub use storage::StorageError;
use storage::{PathKey, StorageKey};

use crate::{Tree, Ui};

impl Ui<'_> {
    /// Named value retained across unmounts and restored by the host.
    /// Give persistent components stable keys if their declarations may move.
    pub fn persisted_state<T: Serialize + DeserializeOwned + 'static>(
        &mut self,
        name: &str,
        init: impl FnOnce() -> T,
    ) -> LocalState<T> {
        let key = self.persisted_key(name);
        self.tree
            .storage
            .get_or_insert_with(Box::default)
            .get(key, init)
    }

    /// Forget one named value in the current logical component.
    pub fn remove_persisted_state(&mut self, name: &str) -> bool {
        if self.tree.storage.is_none() {
            return false;
        }
        let key = self.persisted_key(name);
        self.tree
            .storage
            .as_mut()
            .is_some_and(|storage| storage.remove(&key))
    }

    /// Forget every named value in the current logical component.
    pub fn clear_persisted_scope(&mut self) {
        if self.tree.storage.is_none() {
            return;
        }
        let (path, scope) = self.persisted_namespace();
        if let Some(storage) = &mut self.tree.storage {
            storage.clear_scope(&path, scope);
        }
    }

    fn persisted_key(&self, name: &str) -> StorageKey {
        let (path, scope) = self.persisted_namespace();
        StorageKey {
            path,
            scope,
            name: name.to_owned(),
        }
    }

    fn persisted_namespace(&self) -> (Vec<PathKey>, u64) {
        let mut child = self.parent;
        let mut path = Vec::new();
        loop {
            let pod = self.tree.pod(child);
            let Some(parent) = pod.parent else {
                break;
            };
            path.push(PathKey::Number(
                self.tree.checkpoint_key(child, pod.scope).0,
            ));
            child = parent;
        }
        path.reverse();
        (path, self.component.map_or(0, |key| key.0))
    }
}

impl Tree {
    /// Export host-managed durable bytes.
    pub fn dump_persisted(&self) -> Result<Vec<u8>, StorageError> {
        self.inner
            .storage
            .as_deref()
            .map_or_else(|| StateStorage::default().dump(), StateStorage::dump)
    }

    /// Atomically restore saved values and invalidate dependent declarations.
    pub fn load_persisted(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        let mut restored = StateStorage::default();
        restored.load(bytes)?;
        restored.take_changed();
        self.inner.storage = Some(Box::new(restored));
        self.inner.memo_generation = self.inner.memo_generation.wrapping_add(1);
        self.needs_rebuild = true;
        Ok(())
    }

    /// Forget all named values and invalidate dependent declarations.
    pub fn clear_persisted(&mut self) {
        if let Some(storage) = &mut self.inner.storage {
            storage.clear();
            if storage.take_changed() {
                self.inner.memo_generation = self.inner.memo_generation.wrapping_add(1);
                self.needs_rebuild = true;
            }
        }
    }

    /// Take the diagnostics for saved slots that could not restore their requested types.
    pub fn take_persisted_resets(&mut self) -> Vec<String> {
        self.inner
            .storage
            .as_mut()
            .map_or_else(Vec::new, |storage| storage.take_resets())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Key, widgets::column};

    #[test]
    fn restores_checkpoint_paths_encoded_with_combined_keys() {
        let site = 42;
        let key = Key::of((Key::generated(site), Key::of("panel")));
        let mut storage = StateStorage::default();
        storage.get(
            StorageKey {
                path: vec![PathKey::Number(key.0)],
                scope: 0,
                name: "value".into(),
            },
            || 73u64,
        );

        let mut tree = Tree::new();
        tree.load_persisted(&storage.dump().unwrap()).unwrap();
        tree.declare(|ui| {
            ui.__with_component_site(site, |ui| {
                column().key("panel").show(ui, |ui| {
                    assert_eq!(*ui.persisted_state("value", || 0u64).read(), 73);
                });
            });
        });
    }
}
