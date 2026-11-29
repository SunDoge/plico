//! Unabridged subtree serialization from MyGO ui/inspector_copy.go at 74c3f26d.
use super::{markup, path};
use crate::{Entity, UiContext};
use std::{collections::HashMap, fmt::Write};

pub(super) fn element(
    cx: &mut UiContext,
    root: Entity,
    target: Entity,
    children: &HashMap<Entity, Vec<Entity>>,
) {
    let mut markup = String::new();
    let mut stack = vec![(target, 0, false)];
    while let Some((id, depth, closing)) = stack.pop() {
        let node = cx.engine.nodes.get(id).expect("declared inspector element");
        let name = path::name(root, id, node.kind);
        if !markup.is_empty() {
            markup.push('\n');
        }
        for _ in 0..depth {
            markup.push_str("  ");
        }
        if closing {
            write!(markup, "</{name}>").unwrap();
            continue;
        }
        write!(markup, "<{name}").unwrap();
        let text = markup::text(node);
        markup::attributes(
            node.identity.key,
            node.semantic_label.as_deref(),
            text,
            |key, value| {
                write!(markup, " {key}=\"{value}\"").unwrap();
            },
        );
        markup.push('>');
        if let Some(items) = children.get(&id) {
            stack.push((id, depth, true));
            stack.extend(items.iter().rev().map(|&child| (child, depth + 1, false)));
        } else {
            write!(markup, "{text}</{name}>").unwrap();
        }
    }
    cx.write_clipboard(markup);
}
