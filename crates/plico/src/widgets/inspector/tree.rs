//! Tree row selection and disclosure state for the element inspector.
use crate::{Entity, Key, Kind, LocalState, prelude::*};
use std::collections::HashMap;

pub(super) struct Elements<'a> {
    pub children: &'a HashMap<Entity, Vec<Entity>>,
    pub selected: &'a LocalState<Option<Entity>>,
    pub reveal: &'a [Entity],
    pub expansion: &'a LocalState<HashMap<Entity, bool>>,
}

impl Elements<'_> {
    pub fn row(&self, cx: &mut UiContext, id: Entity, depth: usize) {
        cx.keyed(id.raw(), |cx| {
            let node = cx.engine.nodes.get(id).expect("declared inspector element");
            let mut title = if depth == 0 {
                "<Root".to_owned()
            } else {
                format!("<{:?}", node.kind)
            };
            match node.identity.key {
                Key::Static(key) => title.push_str(&format!(" key={key:?}")),
                Key::Number(key) => title.push_str(&format!(" key=\"{key}\"")),
                _ => {}
            }
            if let Some(label) = &node.semantic_label {
                title.push_str(&format!(" label={label:?}"));
            }
            title.push('>');
            if matches!(node.kind, Kind::Text | Kind::Button) {
                title.push_str(&node.text);
            }
            let descendants = self.children.get(&id);
            let previous = self.expansion.read().get(&id).copied().unwrap_or(depth < 3);
            let mut open = previous
                || self
                    .reveal
                    .split_last()
                    .is_some_and(|(_, parents)| parents.contains(&id));
            let response = crate::widgets::tree::tree_item_with_reveal(
                cx,
                &title,
                self.selected.get() == Some(id),
                descendants.map(|_| &mut open),
                depth,
                self.reveal.last() == Some(&id),
                |cx| {
                    for &child in descendants.into_iter().flatten() {
                        self.row(cx, child, depth + 1);
                    }
                },
            );
            if open != previous {
                self.expansion.update(|entries| {
                    entries.insert(id, open);
                });
            }
            if response.clicked() {
                self.selected.set(Some(id));
            }
        });
    }
}
