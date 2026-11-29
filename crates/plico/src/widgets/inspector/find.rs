//! Element search follows MyGO ui/inspector_panel.go at revision 74c3f26d.
use super::path;
use crate::{Entity, Key, Kind, Shortcut, prelude::*};
use std::collections::HashMap;

#[derive(Default, Clone, PartialEq)]
struct Search {
    open: bool,
    query: String,
    current: usize,
}

pub(super) fn show(
    cx: &mut UiContext,
    root: Entity,
    children: &HashMap<Entity, Vec<Entity>>,
) -> Option<Entity> {
    let state = cx.state(Search::default);
    let mut search = state.get();
    const FIND: &[Shortcut] = &[Shortcut::primary("f")];
    if cx.scoped_shortcuts(FIND).is_some() {
        search.open = true;
    }
    row(cx).align(Align::Start).children(|cx| {
        text(cx, "Elements").grow(1.).weight(600);
        let mut picking = cx.engine.picking_root() == Some(root);
        if toggle_button(cx, "Pick element", &mut picking).changed() {
            cx.engine.picker.toggle(root);
            cx.request_rebuild();
        }
        if !search.open && button(cx).text("Find elements").ghost().clicked() {
            search.open = true;
        }
    });
    let mut target = None;
    if search.open {
        let mut matches = matching(cx.engine, root, children, &search.query);
        let before = search.query.clone();
        let moved = find_bar(
            cx,
            &mut search.open,
            &mut search.query,
            matches.len(),
            &mut search.current,
        )
        .changed();
        if search.query != before {
            matches = matching(cx.engine, root, children, &search.query);
            search.current = 0;
        }
        if moved || search.query != before {
            target = matches.get(search.current).copied();
        }
    }
    state.set(search);
    target
}

fn matching(
    engine: &crate::Engine,
    root: Entity,
    children: &HashMap<Entity, Vec<Entity>>,
    query: &str,
) -> Vec<Entity> {
    let mut matches = Vec::new();
    if query.is_empty() {
        return matches;
    }
    let query = query.to_lowercase();
    let contains = |s: &str| s.to_lowercase().contains(&query);
    let mut pending = vec![root];
    while let Some(id) = pending.pop() {
        let node = engine.nodes.get(id).expect("declared inspector element");
        if contains(&path::name(root, id, node.kind))
            || node.semantic_label.as_deref().is_some_and(contains)
            || matches!(
                node.kind,
                Kind::Text
                    | Kind::Button
                    | Kind::ButtonBase
                    | Kind::Switch
                    | Kind::Checkbox
                    | Kind::Slider
                    | Kind::ValueControl
            ) && contains(&node.text)
            || match node.identity.key {
                Key::Static(key) => contains(key),
                Key::Number(key) => contains(&key.to_string()),
                _ => false,
            }
        {
            matches.push(id);
        }
        if let Some(items) = children.get(&id) {
            pending.extend(items.iter().rev().copied());
        }
    }
    matches
}
