//! Tree row selection and disclosure state for the element inspector.
use super::markup::{Markup, Palette};
use crate::{Entity, LocalState, prelude::*};
use std::collections::{BTreeSet, HashMap};

pub(super) struct Elements<'a> {
    pub root: Entity,
    pub hovered: &'a std::cell::Cell<Option<Entity>>,
    pub layouts: &'a LocalState<BTreeSet<Entity>>,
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
            let palette = Palette::new(cx.theme().is_dark());
            let title = super::markup::title(
                &name,
                node.identity.key,
                node.semantic_label.as_deref(),
                super::markup::text(node),
                descendants.map(|_| open),
                palette,
            );
            let selected = self.selected.get() == Some(id);
            let reveal = self.reveal.last() == Some(&id);
            let menu = |cx: &mut UiContext| {
                if cx.hovered() {
                    self.hovered.set(Some(id));
                }
                let choice = cx.context_menu(|| {
                    self.selected.set(Some(id));
                    vec![
                        copy_command("copy-element", "Copy element"),
                        crate::ContextMenuItem::Separator,
                        copy_command("copy-styles", "Copy styles"),
                        copy_command("copy-computed", "Copy computed"),
                        copy_command("copy-properties", "Copy properties"),
                    ]
                });
                match choice.as_ref().map(|item| item.command.as_str()) {
                    Some("copy-element") => super::copy::element(cx, self.root, id, self.children),
                    Some("copy-styles") => {
                        let rule = super::styles::Rules::read(cx.engine, self.root, id);
                        cx.write_clipboard(rule.clipboard());
                    }
                    Some("copy-computed") => {
                        if let Some(model) = cx.engine.resolved_box_model(id) {
                            let data =
                                super::computed::Computed::read(cx.engine, self.root, id, model);
                            cx.write_clipboard(data.clipboard());
                        }
                    }
                    Some("copy-properties") => {
                        let props = super::properties::Properties::read(cx.engine, self.root, id);
                        cx.write_clipboard(props.clipboard());
                    }
                    _ => {}
                }
            };
            let layout = super::layout::kind(cx.engine, id, self.children);
            let actions = |cx: &mut UiContext| {
                menu(cx);
                if let Some(layout) = layout {
                    super::layout::badge(cx, id, layout, self.layouts);
                }
            };
            let item = tree_item_base(cx, title.label.as_str(), descendants.map(|_| &mut open))
                .key("opening-tag")
                .selected(selected)
                .children(
                    |button, state| face(button, state, &title, palette, selected, reveal, actions),
                    |group| {
                        group.children(|cx| {
                            for &child in descendants.into_iter().flatten() {
                                self.row(cx, child, depth + 1);
                            }
                        });
                    },
                );
            if descendants.is_some() && open {
                let closing = Markup::closing(&name, palette);
                let close = tree_item_base(cx, closing.label.as_str(), None)
                    .key("closing-tag")
                    .selected(false)
                    .children(
                        |button, state| face(button, state, &closing, palette, false, false, menu),
                        |_| {},
                    );
                if close.response.clicked() {
                    self.selected.set(Some(id));
                }
            }
            if open != previous {
                self.expansion.update(|entries| {
                    entries.insert(id, open);
                });
            }
            if item.response.clicked() {
                self.selected.set(Some(id));
            }
        });
    }
}

fn face(
    button: crate::ButtonBase<'_, '_, '_>,
    state: crate::widgets::TreeItemState,
    markup: &Markup,
    palette: Palette,
    selected: bool,
    reveal: bool,
    actions: impl FnOnce(&mut UiContext),
) -> crate::InnerResponse<()> {
    let mut button = button
        .height(20.)
        .min_height(0.)
        .width_percent(100.)
        .padding(0.)
        .padding_left(4. + state.depth as f32 * 14.)
        .padding_right(6.)
        .align(Align::Center)
        .justify(Justify::Start)
        .gap(2.)
        .radius(0.)
        .hover_background(if selected {
            palette.selected
        } else {
            palette.hover
        });
    if selected {
        button = button.background(palette.selected);
    }
    button.children(|cx| {
        if reveal {
            cx.scroll_into_view();
        }
        if let Some(open) = state.expanded {
            tree_disclosure(cx, if open { "Collapse" } else { "Expand" }, |arrow| {
                arrow
                    .width(10.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .min_width(0.)
                    .height(20.)
                    .min_height(0.)
                    .shrink(0.)
                    .padding(0.)
                    .children(|cx| {
                        svg(
                            cx,
                            if open {
                                &crate::icons::CHEVRON_DOWN
                            } else {
                                &crate::icons::CHEVRON_RIGHT
                            },
                        )
                        .size(10., 10.)
                        .color(palette.muted);
                    })
            });
        } else {
            column(cx).width(10.).shrink(0.).end();
        }
        text(cx, &markup.label)
            .spans(&markup.spans)
            .font_size(12)
            .no_wrap()
            .ellipsis(true)
            .min_width(0.);
        actions(cx);
    })
}

fn copy_command(id: &str, label: &str) -> crate::ContextMenuItem {
    crate::ContextMenuItem::Item {
        id: id.into(),
        label: label.into(),
        enabled: true,
        checked: false,
    }
}
