//! Docked element tree following MyGO ui/inspector.go and inspector_panel.go
//! at 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
mod computed;
mod copy;
mod find;
mod highlight;
mod issues;
mod layout;
mod markup;
mod path;
pub(crate) mod performance;
mod properties;
mod resize;
mod styles;
mod tree;
use crate::{Entity, prelude::*};
use std::collections::{BTreeSet, HashMap};

/// Window-owned inspector controls. Forward application key events here so a
/// shortcut can open the dock and arm the picker even when no control has focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InspectorState {
    pub open: bool,
    toggle_picker: bool,
}

impl InspectorState {
    pub fn handle_key(&mut self, event: &crate::KeyEvent) -> bool {
        use crate::{Modifiers, Shortcut};
        let inspector_key = if cfg!(target_os = "macos") {
            Shortcut::new("i", Modifiers::META.union(Modifiers::ALT))
        } else {
            Shortcut::primary("i").shift()
        };
        if Shortcut::new("F12", Modifiers::empty()).matches(event) || inspector_key.matches(event) {
            self.open = !self.open;
            self.toggle_picker = false;
        } else if Shortcut::primary("c").shift().matches(event) {
            self.open = true;
            self.toggle_picker = !self.toggle_picker;
        } else {
            return false;
        }
        true
    }

    pub fn show<R>(&mut self, cx: &mut UiContext, content: impl FnOnce(&mut UiContext) -> R) -> R {
        dock(
            cx,
            self.open,
            std::mem::take(&mut self.toggle_picker),
            content,
        )
    }
}

/// Declare a bounded content area with an optional element inspector docked on
/// the right. Keeping this wrapper mounted preserves content identity as the
/// panel opens and closes. Only the open panel indexes declaration edges.
pub fn inspector<R>(
    cx: &mut UiContext,
    open: bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> R {
    dock(cx, open, false, content)
}

fn dock<R>(
    cx: &mut UiContext,
    open: bool,
    toggle_picker: bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> R {
    let inherited_direction = cx.inherited.layout.direction;
    let below = resize::below(
        cx.viewport_size()[0],
        cfg!(any(target_os = "ios", target_os = "android")),
    );
    row(cx)
        .flex_direction(if below {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        })
        .width_percent(100.)
        .height_percent(100.)
        .align(Align::Stretch)
        .direction(Direction::Ltr)
        .children(|cx| {
            let requested_width = cx.state(|| 420_f32);
            let override_direction = cx.state(|| None::<Direction>);
            let direction = override_direction.get().unwrap_or(inherited_direction);
            let content_area = column(cx);
            let content_area = if below {
                content_area.height(0.).min_height(0.)
            } else {
                content_area.width(0.)
            };
            let (start, root, result) = content_area
                .grow(1.)
                .min_width(0.)
                .clip(true)
                .direction(direction)
                .children(|cx| (cx.engine.declaration_edges().len(), cx.parent, content(cx)))
                .inner;
            performance::History::track(&mut cx.engine.inspector_performance, root, open);
            if !open {
                cx.engine.picker.close(root);
            }
            if open {
                const PICK: &[crate::Shortcut] = &[crate::Shortcut::primary("c").shift()];
                if cx.scoped_shortcuts(PICK).is_some() || toggle_picker {
                    cx.engine.picker.toggle(root);
                }
                let mut children = HashMap::<Entity, Vec<Entity>>::new();
                for &(parent, entity) in &cx.engine.declaration_edges()[start..] {
                    children.entry(parent).or_default().push(entity);
                }
                let layouts = cx.state(BTreeSet::<Entity>::new);
                layout::overlays(cx, root, &children, &layouts);
                let width = cx.layout_size().unwrap_or(cx.viewport_size())[0];
                let panel_width = resize::width(width, requested_width.get());
                let panel_area = column(cx);
                let panel_area = if below {
                    panel_area
                        .width_percent(100.)
                        .height_percent(55.)
                        .min_height(0.)
                } else {
                    panel_area.width(panel_width)
                };
                let target = panel_area
                    .shrink(0.)
                    .min_width(0.)
                    .padding(8)
                    .gap(6)
                    .background(Color::Panel)
                    .children(|cx| {
                        panel(
                            cx,
                            root,
                            &children,
                            &layouts,
                            direction,
                            &override_direction,
                        )
                    })
                    .inner;
                if !below {
                    resize::handle(cx, width, panel_width, &requested_width);
                }
                if let Some(target) = cx.engine.picker.hover(root).or(target) {
                    highlight::show(cx, root, target);
                }
            }
            result
        })
        .inner
}

fn panel(
    cx: &mut UiContext,
    root: Entity,
    children: &HashMap<Entity, Vec<Entity>>,
    layouts: &crate::LocalState<BTreeSet<Entity>>,
    direction: Direction,
    override_direction: &crate::LocalState<Option<Direction>>,
) -> Option<Entity> {
    let page = cx.state(|| 0usize);
    let mut tab = if cx.engine.picking_root() == Some(root) {
        0
    } else {
        page.get()
    };
    let count = cx.engine.declaration_issues.len();
    let issues = (count > 0).then(|| format!("Issues {count}"));
    row(cx).align(Align::Center).gap(4).children(|cx| {
        let mut picking = cx.engine.picking_root() == Some(root);
        if tooltip(cx, "Select an element in the window to inspect it")
            .children(|cx| {
                toggle_button(cx, "Pick element", &mut picking)
                    .children(|cx| {
                        icon(cx, &crate::icons::SQUARE_MOUSE_POINTER).size(16., 16.);
                    })
                    .changed()
            })
            .inner
        {
            cx.engine.picker.toggle(root);
            tab = 0;
            cx.request_rebuild();
        }
        column(cx)
            .grow(1.)
            .min_width(0.)
            .scroll_x(true)
            .children(|cx| {
                tabs(
                    cx,
                    &mut tab,
                    &[
                        "Elements",
                        "Performance",
                        issues.as_deref().unwrap_or("Issues"),
                    ],
                );
            });
        let mut rtl = direction == Direction::Rtl;
        if tooltip(cx, "Lay the inspected content out right to left")
            .children(|cx| toggle_button(cx, "RTL", &mut rtl).changed())
            .inner
        {
            override_direction.set(Some(if rtl { Direction::Rtl } else { Direction::Ltr }));
            cx.request_rebuild();
        }
    });
    page.set(tab);
    if tab == 2 {
        issues::panel(cx);
        return None;
    }
    if tab == 1 {
        performance::panel(cx, children.values().map(Vec::len).sum::<usize>() + 1);
        return None;
    }
    let hovered = std::cell::Cell::new(None);
    let mut tree_focus = false;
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
    let picked = cx.engine.picker.take(root);
    if let Some(target) = find::show(cx, root, children).or(picked)
        && cx
            .engine
            .nodes
            .get(target)
            .is_some_and(|n| n.touched == cx.engine.epoch)
    {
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
                    tree_focus = cx.engine.focused_within_entity(cx.parent).is_some();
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
                        layouts,
                        hovered: &hovered,
                    }
                    .row(cx, root, 0);
                });
        });
    reveal.commit(Vec::new());
    if let Some(entity) = selected.get()
        && let Some(target) = path::trail(cx, root, entity, &hovered)
    {
        selected.set(Some(target));
        reveal.set(path::ancestors(cx.engine, root, target));
    }
    if let Some(entity) = selected.get() {
        let choice = cx.state(|| 0usize);
        let mut tab = choice.get();
        tabs(cx, &mut tab, &["Styles", "Computed", "Properties"]);
        choice.set(tab);
        if tab == 0 {
            styles::Rules::read(cx.engine, root, entity).show(cx);
        } else if tab == 1 {
            if let Some(model) = cx.engine.resolved_box_model(entity) {
                computed::Computed::read(cx.engine, root, entity, model).show(cx, entity);
            }
        } else {
            properties::Properties::read(cx.engine, root, entity).show(cx, entity);
        }
    }
    hovered
        .get()
        .or_else(|| selected.get().filter(|_| tree_focus))
}
