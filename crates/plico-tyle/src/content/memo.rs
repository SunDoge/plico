//! Cache immutable declarations, never VM handles or native props.
use std::{collections::HashMap, sync::Arc};

use super::{ContentBuilder, Declaration, Fragment, MAX_NODES, ScriptError};

#[derive(Clone, Default)]
pub(crate) struct MemoCache(Option<Arc<HashMap<u64, Entry>>>);

#[derive(Clone)]
struct Entry {
    revision: i64,
    fragment: Arc<Fragment>,
}

#[derive(Default)]
pub(crate) struct Memos {
    pub previous: MemoCache,
    pub next: MemoCache,
    recording: Option<Recording>,
}

struct Recording {
    depth: usize,
    key: u64,
    revision: i64,
    start: usize,
    native_start: usize,
}

impl ContentBuilder {
    pub fn memo(&mut self, site: u64, revision: i64) -> Result<bool, ScriptError> {
        self.keyed(site, "")?;
        if self.memos.recording.is_some() {
            return Ok(true); // Nested blocks share the outer revision.
        }
        let key = self.memo_identity(site);
        if let Some(entry) = self
            .memos
            .previous
            .0
            .as_ref()
            .and_then(|map| map.get(&key))
            .filter(|entry| entry.revision == revision)
            .cloned()
        {
            self.scopes.pop();
            self.attach(key, entry, false)?;
            return Ok(false);
        }
        self.memos.recording = Some(Recording {
            depth: self.scopes.len(),
            key,
            revision,
            start: self.content.tree.nodes.len(),
            native_start: self.content.props.len(),
        });
        Ok(true)
    }

    pub(super) fn finish_memo(&mut self) -> Result<(), ScriptError> {
        let Some(r) = self
            .memos
            .recording
            .take_if(|r| r.depth == self.scopes.len() + 1)
        else {
            return Ok(());
        };
        // Native props belong to this frame only. Keep these nodes in place.
        if r.native_start != self.content.props.len() || r.start == self.content.tree.nodes.len() {
            return Ok(());
        }
        let parent = self.parent();
        let tree = &mut self.content.tree;
        let mut nodes = tree.nodes.split_off(r.start);
        let siblings = tree.children_mut(parent);
        let mut roots = siblings.split_off(siblings.partition_point(|&i| i < r.start));
        for i in roots
            .iter_mut()
            .chain(nodes.iter_mut().flat_map(|n| &mut n.children))
        {
            *i -= r.start;
        }
        self.attach(
            r.key,
            Entry {
                revision: r.revision,
                fragment: Arc::new(Fragment { nodes, roots }),
            },
            true,
        )
    }

    fn attach(&mut self, key: u64, entry: Entry, recorded: bool) -> Result<(), ScriptError> {
        let fragment = &entry.fragment;
        if !recorded {
            self.count += fragment.nodes.len();
        }
        if self.count > MAX_NODES {
            return Err(ScriptError::invalid("UI declaration limit exceeded"));
        }
        let parent = self.parent();
        for &index in &fragment.roots {
            let root = fragment.nodes[index].key;
            // On a miss the original roots are already registered.
            if !recorded {
                self.register(parent, root)?;
            }
            self.content
                .tree
                .append(parent, root, Declaration::Shared(fragment.clone(), index));
        }
        Arc::make_mut(self.memos.next.0.get_or_insert_with(Arc::default)).insert(key, entry);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{UiBuilder, UiKind};

    #[test]
    fn reuse_attaches_one_root_but_counts_all_descendants() {
        let mut first = ContentBuilder::default();
        let node = |kind| UiBuilder {
            kind,
            properties: vec![],
        };
        assert!(first.memo(1, 0).unwrap());
        first.declare(2, node(UiKind::Column), true).unwrap();
        for site in 0..MAX_NODES - 1 {
            first
                .declare(site as u64, node(UiKind::Divider), false)
                .unwrap();
        }
        first.close().unwrap();
        first.close().unwrap();
        let mut next = ContentBuilder::default();
        next.memos.previous = first.memos.next;
        assert!(!next.memo(1, 0).unwrap());
        assert_eq!(next.content.tree.nodes.len(), 1);
        assert_eq!(next.count, MAX_NODES);
        assert!(next.declare(3, node(UiKind::Spacer), false).is_err());
    }
}
