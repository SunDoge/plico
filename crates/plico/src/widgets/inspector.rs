//! Docked element tree following MyGO ui/inspector.go and inspector_panel.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
mod copy;
mod find;
mod markup;
mod path;
mod tree;
use crate::{Entity, Kind, prelude::*};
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
    let reveal = cx.state(Vec::<Entity>::new);
    let expansion = cx.state(HashMap::<Entity, bool>::new);
    if expansion.read().keys().any(|id| !children.contains_key(id)) {
        expansion.update(|entries| entries.retain(|id, _| children.contains_key(id)));
    }
    if let Some(target) = find::show(cx, root, children) {
        selected.set(Some(target));
        reveal.set(path::ancestors(cx.engine, root, target));
    }
    column(cx)
        .grow(1.)
        .min_height(0.)
        .scroll_y(true)
        .children(|cx| {
            tree_base(cx)
                .font_family(crate::FontFamily::Monospace)
                .aria_label("Elements")
                .children(|cx| {
                    const COPY: &[crate::Shortcut] = &[crate::Shortcut::primary("c")];
                    if cx.scoped_shortcuts(COPY).is_some()
                        && let Some(id) = selected.get()
                    {
                        copy::element(cx, root, id, children);
                    }
                    tree::Elements {
                        root,
                        children,
                        selected: &selected,
                        reveal: &reveal.read(),
                        expansion: &expansion,
                    }
                    .row(cx, root, 0);
                });
        });
    reveal.commit(Vec::new());
    if let Some(entity) = selected.get()
        && let Some(target) = path::trail(cx, root, entity)
    {
        selected.set(Some(target));
        reveal.set(path::ancestors(cx.engine, root, target));
    }
    if let Some(entity) = selected.get()
        && let Some(node) = cx.engine.node(entity)
    {
        let kind = path::name(root, entity, node.kind);
        let label = node.semantic_label.map(str::to_owned);
        let text_value = (node.kind == Kind::Text).then(|| node.content.to_owned());
        let direction = format!("{:?}", node.style.layout.direction);
        column(cx)
            .key(entity.raw())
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
