//! Tree row selection and disclosure state for the element inspector.
use crate::{Entity, Kind, LocalState, prelude::*};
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
            let name = if depth == 0 {
                "Root".to_owned()
            } else {
                format!("{:?}", node.kind)
            };
            let descendants = self.children.get(&id);
            let previous = self.expansion.read().get(&id).copied().unwrap_or(depth < 3);
            let mut open = previous
                || self
                    .reveal
                    .split_last()
                    .is_some_and(|(_, parents)| parents.contains(&id));
            let title = super::markup::title(
                &name,
                node.identity.key,
                node.semantic_label.as_deref(),
                if matches!(node.kind, Kind::Text | Kind::Button) {
                    &node.text
                } else {
                    ""
                },
                descendants.map(|_| open),
            );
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
                    cx.keyed("closing-tag", |cx| {
                        if tree_item(cx, &format!("</{name}>"), false, None, depth, |_| {})
                            .clicked()
                        {
                            self.selected.set(Some(id));
                        }
                    });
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
