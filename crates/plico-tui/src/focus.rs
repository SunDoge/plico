//! Tab order follows visible declarations, with cyclic traversal in either direction.
//! Reference: MyGO ui/input.go at 74c3f26d (licenses/MyGo-MIT.txt in the workspace root).
use plico::{KeyEvent, KeyPhase, Modifiers};
use plico_tree::NodeId;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Focus {
    pub(super) active: Option<NodeId>,
    pub(super) pending: HashMap<NodeId, Vec<KeyEvent>>,
    order: Vec<NodeId>,
}

impl Focus {
    pub(super) fn dispatch(&mut self, key: KeyEvent) -> bool {
        let navigation = key.key == "Tab" && (key.modifiers - Modifiers::SHIFT).is_empty();
        if navigation && !self.order.is_empty() {
            if key.phase == KeyPhase::Down && !key.synthetic {
                self.advance(key.modifiers.shift());
            }
            return true;
        }
        if let Some(active) = self.active {
            self.pending.entry(active).or_default().push(key);
            return true;
        }
        false
    }

    fn advance(&mut self, backward: bool) {
        let current = self.order.iter().position(|&id| Some(id) == self.active);
        let index = match (current, backward) {
            (Some(index), false) => (index + 1) % self.order.len(),
            (Some(index), true) if index > 0 => index - 1,
            (_, true) => self.order.len() - 1,
            (None, false) => 0,
        };
        self.active = Some(self.order[index]);
    }

    pub(super) fn commit(&mut self, order: Vec<NodeId>) {
        self.active = self.active.filter(|id| order.contains(id));
        self.order = order;
    }
}
