//! Docked element tree following MyGO ui/inspector.go and inspector_panel.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Entity, Key, Kind, prelude::*};
use std::collections::HashMap;

/// Declare a bounded content area with an optional element inspector docked on
/// the right. Keeping this wrapper mounted preserves content identity as the
/// panel opens and closes. Only the open panel indexes declaration edges.
pub fn inspector<R>(
    cx: &mut UiContext,
    open: bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> R {
    let direction = cx.inherited.layout.direction;
    row(cx)
        .width_percent(100.)
        .height_percent(100.)
        .align(Align::Stretch)
        .direction(Direction::Ltr)
        .children(|cx| {
            let (start, root, result) = column(cx)
                .width(0.)
                .grow(1.)
                .min_width(0.)
                .clip(true)
                .direction(direction)
                .children(|cx| (cx.engine.declaration_edges().len(), cx.parent, content(cx)))
                .inner;
            if open {
                let mut children = HashMap::<Entity, Vec<Entity>>::new();
                for &(parent, entity) in &cx.engine.declaration_edges()[start..] {
                    children.entry(parent).or_default().push(entity);
                }
                let width = cx.layout_size().unwrap_or(cx.viewport_size())[0];
                let panel_width = if width < 520. {
                    width / 2.
                } else {
                    420_f32.min(width - 160.)
                };
                column(cx)
                    .width(panel_width)
                    .shrink(0.)
                    .min_width(0.)
                    .padding(8)
                    .gap(6)
                    .background(Color::Panel)
                    .children(|cx| panel(cx, root, &children));
            }
            result
        })
        .inner
}

fn panel(cx: &mut UiContext, root: Entity, children: &HashMap<Entity, Vec<Entity>>) {
    let selected = cx.state(|| None);
    if selected.get().is_some_and(|id| {
        cx.engine
            .nodes
            .get(id)
            .is_none_or(|n| n.touched != cx.engine.epoch)
    }) {
        selected.set(None);
    }
    text(cx, "Elements").weight(600);
    column(cx)
        .grow(1.)
        .min_height(0.)
        .scroll_y(true)
        .children(|cx| {
            tree_base(cx).aria_label("Elements").children(|cx| {
                for &child in children.get(&root).into_iter().flatten() {
                    element(cx, child, 0, children, &selected);
                }
            });
        });
    if let Some(entity) = selected.get()
        && let Some(node) = cx.engine.node(entity)
    {
        let kind = format!("{:?}", node.kind);
        let label = node.semantic_label.map(str::to_owned);
        let text_value = (node.kind == Kind::Text).then(|| node.content.to_owned());
        let direction = format!("{:?}", node.style.layout.direction);
        column(cx)
            .max_height(Length::Percent(45.))
            .scroll_y(true)
            .children(|cx| {
                for (name, value) in [
                    ("Element", Some(kind)),
                    ("Label", label),
                    ("Text", text_value),
                    ("Direction", Some(direction)),
                ] {
                    if let Some(value) = value {
                        cx.keyed(name, |cx| property_field(cx, name, &value));
                    }
                }
            });
    }
}

fn element(
    cx: &mut UiContext,
    id: Entity,
    depth: usize,
    children: &HashMap<Entity, Vec<Entity>>,
    selected: &crate::LocalState<Option<Entity>>,
) {
    cx.keyed(id.raw(), |cx| {
        let node = cx.engine.nodes.get(id).expect("declared inspector element");
        let mut title = format!("<{:?}", node.kind);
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
        let descendants = children.get(&id);
        let expanded = cx.state(|| depth < 3);
        let mut open = expanded.get();
        let response = tree_item(
            cx,
            &title,
            selected.get() == Some(id),
            descendants.map(|_| &mut open),
            depth,
            |cx| {
                for &child in descendants.into_iter().flatten() {
                    element(cx, child, depth + 1, children, selected);
                }
            },
        );
        expanded.set(open);
        if response.clicked() {
            selected.set(Some(id));
        }
    });
}
