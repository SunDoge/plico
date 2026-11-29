//! Element trail from MyGO ui/inspector_panel.go, revision 74c3f26d.
use crate::{Engine, Entity, Kind, WidgetRole, prelude::*};

pub(super) fn ancestors(engine: &Engine, root: Entity, entity: Entity) -> Vec<Entity> {
    let mut path = Vec::new();
    for id in std::iter::successors(Some(entity), |&id| engine.parent(id)) {
        path.push(id);
        if id == root {
            path.reverse();
            return path;
        }
    }
    Vec::new()
}

pub(super) fn name(root: Entity, entity: Entity, kind: Kind) -> String {
    if entity == root {
        "Root".to_owned()
    } else {
        format!("{kind:?}")
    }
}

pub(super) fn selector(engine: &Engine, root: Entity, id: Entity) -> String {
    use crate::Key;
    use std::fmt::Write;
    let node = engine.nodes.get(id).expect("declared inspector element");
    let mut selector = name(root, id, node.kind);
    match node.identity.key {
        Key::Static(key) => {
            write!(selector, "#{key}").unwrap();
        }
        Key::Number(key) => {
            write!(selector, "#{key}").unwrap();
        }
        _ => {}
    }
    selector
}

pub(super) fn trail(
    cx: &mut UiContext,
    root: Entity,
    selected: Entity,
    hovered: &std::cell::Cell<Option<Entity>>,
) -> Option<Entity> {
    let path = ancestors(cx.engine, root, selected);
    scroll_horizontal(cx)
        .height(24.)
        .min_width(0.)
        .shrink(0.)
        .semantic_role(WidgetRole::Navigation)
        .aria_label("Element path")
        .background(Color::Control)
        .children(|cx| {
            let previous = cx.state(|| None);
            if previous.get() != Some(selected) {
                cx.scroll_to_x(f32::MAX);
                previous.commit(Some(selected));
            }
            row(cx)
                .gap(1.)
                .padding_x(4.)
                .height_percent(100.)
                .shrink(0.)
                .align(Align::Center)
                .font_family(crate::FontFamily::Monospace)
                .children(|cx| {
                    let mut clicked = None;
                    for entity in path {
                        let kind = cx
                            .engine
                            .nodes
                            .get(entity)
                            .expect("inspected ancestor")
                            .kind;
                        let name = name(root, entity, kind);
                        let active = entity == selected;
                        let mut crumb = button_base(cx, &name)
                            .key(entity.raw())
                            .min_height(0.)
                            .shrink(0.)
                            .padding_x(6.)
                            .padding_y(2.)
                            .radius(3.)
                            .selected(active);
                        if active {
                            crumb = crumb.background(Color::Accent);
                        }
                        if crumb
                            .hover_background(if active {
                                Color::Accent
                            } else {
                                Color::ControlHover
                            })
                            .children(|cx| {
                                if cx.hovered() {
                                    hovered.set(Some(entity));
                                }
                                text(cx, &name)
                                    .font_size(11)
                                    .color(if active {
                                        Color::OnAccent
                                    } else {
                                        Color::Foreground
                                    })
                                    .no_wrap()
                                    .semantic_hidden();
                            })
                            .response
                            .clicked()
                        {
                            clicked = Some(entity);
                        }
                    }
                    clicked
                })
                .inner
        })
        .inner
}
