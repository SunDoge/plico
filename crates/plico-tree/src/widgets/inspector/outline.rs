use std::collections::HashMap;

use crate::{
    NodeId, Ui, Widget,
    tree::TreeInner,
    widgets::{ButtonWidget, TextWidget, tree_item},
};

pub(super) struct Outline {
    pub id: NodeId,
    pub name: String,
    children: Vec<Self>,
}

impl Outline {
    pub(super) fn snapshot(tree: &TreeInner, id: NodeId, root: bool) -> Option<Self> {
        let pod = tree.get_pod(id)?;
        let widget = pod.widget.as_deref()?;
        let name = if root {
            "Content".into()
        } else if let Some(text) = widget.as_any().downcast_ref::<TextWidget>() {
            format!("Text · {}", text.content)
        } else if let Some(button) = widget.as_any().downcast_ref::<ButtonWidget>() {
            format!("Button · {}", button.label)
        } else {
            name(widget).into()
        };
        Some(Self {
            id,
            name,
            children: pod
                .children
                .iter()
                .filter_map(|&(_, child)| Self::snapshot(tree, child, false))
                .collect(),
        })
    }

    pub(super) fn find(&self, target: NodeId) -> Option<&Self> {
        if self.id == target {
            Some(self)
        } else {
            self.children.iter().find_map(|child| child.find(target))
        }
    }

    pub(super) fn reveal(&self, target: NodeId, expanded: &mut HashMap<NodeId, bool>) -> bool {
        if self.id == target {
            return true;
        }
        if self
            .children
            .iter()
            .any(|child| child.reveal(target, expanded))
        {
            expanded.insert(self.id, true);
            return true;
        }
        false
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui<'_>,
        selected: &mut Option<NodeId>,
        expanded: &mut HashMap<NodeId, bool>,
        depth: usize,
    ) {
        let mut open = expanded.get(&self.id).copied().unwrap_or(depth < 2);
        let initial = open;
        ui.keyed(self.id, |ui| {
            if tree_item(
                ui,
                &self.name,
                *selected == Some(self.id),
                (!self.children.is_empty()).then_some(&mut open),
                depth,
                |_| {},
            )
            .clicked()
            {
                *selected = Some(self.id);
                ui.request_rebuild();
            }
        });
        if initial != open {
            expanded.insert(self.id, open);
        }
        if open {
            for child in &self.children {
                child.show(ui, selected, expanded, depth + 1);
            }
        }
    }
}

fn name(widget: &dyn Widget) -> &'static str {
    let name = widget
        .inspection_type()
        .rsplit("::")
        .next()
        .unwrap_or("Widget");
    name.strip_suffix("Widget")
        .filter(|name| !name.is_empty())
        .unwrap_or(name)
}
