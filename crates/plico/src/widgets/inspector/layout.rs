//! Flex layout inspection from MyGO ui/inspector_layout.go at revision 74c3f26d.
use crate::{Engine, Entity, Kind, LocalState, WidgetRole, prelude::*};
use std::collections::{BTreeSet, HashMap};

type Children = HashMap<Entity, Vec<Entity>>;
mod geometry;
use geometry::{drawing, flex_room, intersection};

fn in_flow(engine: &Engine, id: Entity) -> bool {
    engine.nodes.get(id).is_some_and(|n| {
        n.style.layout.display != Display::None && n.style.layout.position != Position::Absolute
    })
}

pub(super) fn is_flex(engine: &Engine, id: Entity, children: &Children) -> bool {
    engine.nodes.get(id).is_some_and(|n| {
        matches!(n.kind, Kind::Row | Kind::Column) && n.style.layout.display == Display::Flex
    }) && children.get(&id).is_some_and(|items| {
        items
            .iter()
            .filter(|&&child| in_flow(engine, child))
            .nth(1)
            .is_some()
    })
}

pub(super) fn badge(cx: &mut UiContext, id: Entity, enabled: &LocalState<BTreeSet<Entity>>) {
    let on = enabled.read().contains(&id);
    let mut badge = cx
        .tree_row_action("flex")
        .key("layout-badge")
        .semantic_role(WidgetRole::ToggleButton)
        .checked(on)
        .tab_stop(false)
        .shrink(0.)
        .margin_left(4.)
        .padding_x(4.)
        .padding_y(0.)
        .min_width(0.)
        .min_height(0.)
        .height(15.)
        .radius(3.);
    if on {
        badge = badge.background(Color::Accent);
    } else {
        badge = badge.border(1., Color::Border);
    }
    if badge
        .children(|cx| {
            column(cx)
                .tooltip("Show the room between its children")
                .children(|cx| {
                    text(cx, "flex")
                        .font_size(10)
                        .color(if on { Color::OnAccent } else { Color::Muted })
                        .semantic_hidden();
                });
        })
        .response
        .clicked()
    {
        enabled.update(|set| {
            if on {
                set.remove(&id);
            } else {
                set.insert(id);
            }
        });
    }
}

pub(super) fn overlays(
    cx: &mut UiContext,
    root: Entity,
    children: &Children,
    enabled: &LocalState<BTreeSet<Entity>>,
) {
    if enabled.read().is_empty() {
        return;
    }
    if enabled
        .read()
        .iter()
        .any(|&id| !is_flex(cx.engine, id, children))
    {
        enabled.update(|set| set.retain(|&id| is_flex(cx.engine, id, children)));
    }
    let origin = cx.presentation_bounds();
    let viewport = cx.engine.presentation_bounds(root);
    for &id in enabled.read().iter() {
        let bounds = cx.engine.presentation_bounds(id);
        let boxes: Vec<_> = children[&id]
            .iter()
            .copied()
            .filter(|&child| in_flow(cx.engine, child))
            .map(|child| (child, cx.engine.presentation_bounds(child)))
            .collect();
        let (Some(origin), Some(viewport), Some(bounds)) = (origin, viewport, bounds) else {
            continue;
        };
        let node = cx.engine.nodes.get(id).unwrap();
        let style = node.style;
        let horizontal = style
            .layout
            .flex_direction
            .map_or(node.kind == Kind::Row, |d| {
                matches!(d, FlexDirection::Row | FlexDirection::RowReverse)
            });
        let wrapped = style.layout.flex_wrap.unwrap_or_default() != FlexWrap::NoWrap;
        let width = cx
            .engine
            .parent(id)
            .and_then(|p| cx.engine.layout_size(p))
            .map_or(bounds[2] - bounds[0], |s| s[0]);
        let [t, r, b, l] = sides(style.resolved_edges("padding"), width);
        let border = style.border_width;
        let content = [
            bounds[0] + l + border,
            bounds[1] + t + border,
            bounds[2] - r - border,
            bounds[3] - b - border,
        ];
        let mut items = Vec::new();
        for (child, rect) in boxes {
            if let Some(mut rect) = rect {
                let [t, r, b, l] = sides(
                    cx.engine
                        .nodes
                        .get(child)
                        .unwrap()
                        .style
                        .resolved_edges("margin"),
                    content[2] - content[0],
                );
                rect = [rect[0] - l, rect[1] - t, rect[2] + r, rect[3] + b];
                items.push(rect);
            }
        }
        let mut visible = intersection(content, viewport);
        let mut ancestor = cx.engine.parent(id);
        while let Some(parent) = ancestor {
            if parent == root {
                break;
            }
            let n = cx.engine.nodes.get(parent).unwrap();
            if n.style.clip || n.style.scroll_y || n.style.scroll_x {
                visible =
                    visible.and_then(|r| intersection(r, cx.engine.presentation_bounds(parent)?));
            }
            ancestor = cx.engine.parent(parent);
        }
        let Some(clip) = visible else { continue };
        let room = flex_room(content, items, horizontal, wrapped);
        let width = clip[2] - clip[0];
        let height = clip[3] - clip[1];
        cx.keyed(id.raw(), |cx| {
            column(cx)
                .key("flex-overlay")
                .absolute(clip[0] - origin[0], clip[1] - origin[1])
                .width(width)
                .height(height)
                .clip(true)
                .semantic_hidden(true)
                .children(|cx| {
                    svg_source(cx, drawing(clip, content, &room)).size(width, height);
                });
        });
    }
}

fn sides(edges: crate::Edges<Length>, width: f32) -> [f32; 4] {
    edges.values().map(|v| match v {
        Length::Px(px) => px,
        Length::Percent(p) => width * p / 100.,
        Length::Auto => 0.,
    })
}
