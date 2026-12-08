//! Contextual actions for shaped links, following MyGO ui/markdown/view.go.
use std::collections::HashMap;

use kurbo::Point;
use plico::{ContextMenuItem, InlineLinkMenuBuilder, InlineLinkMenuSelection};

use crate::{Key, NodeId, Ui, tree::TreeInner, widgets::TextWidget};

use super::text_widget;

#[derive(Default)]
pub(super) struct InlineMenus {
    builders: HashMap<NodeId, InlineLinkMenuBuilder>,
    selections: HashMap<NodeId, InlineLinkMenuSelection>,
}

impl InlineMenus {
    pub(super) fn remove(&mut self, scope: NodeId) {
        self.builders.remove(&scope);
        self.selections.remove(&scope);
    }
}

impl Ui<'_> {
    /// Supply contextual commands for links within the current selectable container.
    pub fn inline_link_menu(&mut self, build: Option<InlineLinkMenuBuilder>) {
        let menus = &mut self.tree.text_selection.inline_menus;
        if let Some(build) = build {
            menus.builders.insert(self.parent, build);
        } else {
            menus.remove(self.parent);
        }
    }

    /// Receive a selected command from the current selectable container.
    pub fn take_inline_link_menu_selection(&mut self) -> Option<InlineLinkMenuSelection> {
        self.tree
            .text_selection
            .inline_menus
            .selections
            .remove(&self.parent)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Target {
    pub(super) scope: NodeId,
    pub(super) paragraph: NodeId,
    pub(super) index: usize,
    key: Key,
}

pub(super) struct InlineMenu {
    pub(super) target: Target,
    pub(super) items: Vec<ContextMenuItem>,
    commands: Vec<String>,
}

impl TreeInner {
    fn inline_menu_target(&self, paragraph: NodeId, index: usize) -> Option<Target> {
        let scope = self.text_selection.scope_of(self, paragraph)?;
        self.text_selection.inline_menus.builders.get(&scope)?;
        let (link, key) = text_widget(self, paragraph)?.inline_link(index)?;
        (!link.url().is_empty() && !link.url().starts_with('#') && self.in_active_modal(paragraph))
            .then_some(Target {
                scope,
                paragraph,
                index,
                key,
            })
    }

    pub(super) fn inline_menu_at(&self, point: Point) -> Option<Target> {
        let (_, paragraph) = self.text_selection.hit(self, point)?;
        let local = Point::ORIGIN + self.get_pod(paragraph)?.world_to_local(point);
        let index = text_widget(self, paragraph)?.inline_menu_at(local)?;
        self.inline_menu_target(paragraph, index)
    }

    fn focused_menu_link(&self) -> Option<Target> {
        let target = self.focused_widget()?;
        let index = TextWidget::focused_inline_index(target.widget.as_deref()?)?;
        self.inline_menu_target(target.parent?, index)
    }

    pub(super) fn build_inline_menu(&self, pointer: Option<Point>) -> Option<InlineMenu> {
        let target = match pointer {
            Some(point) => self.inline_menu_at(point),
            None => self.focused_menu_link(),
        }?;
        let link = text_widget(self, target.paragraph)?
            .inline_link(target.index)?
            .0;
        let build = self
            .text_selection
            .inline_menus
            .builders
            .get(&target.scope)?;
        let mut items = build(link.url());
        if items.is_empty() {
            return None;
        }
        let mut commands = Vec::new();
        encode_commands(&mut items, &mut commands);
        Some(InlineMenu {
            target,
            items,
            commands,
        })
    }

    pub(super) fn finish_inline_menu(&mut self, menu: InlineMenu, command: &str) -> bool {
        let target = menu.target;
        let Some(index) = command
            .strip_prefix("link-")
            .and_then(|index| index.parse::<usize>().ok())
        else {
            return false;
        };
        if self.inline_menu_target(target.paragraph, target.index) != Some(target) {
            return false;
        }
        let Some(command) = menu.commands.into_iter().nth(index) else {
            return false;
        };
        let Some((link, _)) =
            text_widget(self, target.paragraph).and_then(|text| text.inline_link(target.index))
        else {
            return false;
        };
        let selection = InlineLinkMenuSelection {
            destination: link.url().to_owned(),
            command,
        };
        self.text_selection
            .inline_menus
            .selections
            .insert(target.scope, selection);
        self.pending_inline_event = Some(target.scope);
        true
    }
}

fn encode_commands(items: &mut [ContextMenuItem], commands: &mut Vec<String>) {
    for item in items {
        let (id, enabled) = match item {
            ContextMenuItem::Item { id, enabled, .. }
            | ContextMenuItem::Checkbox { id, enabled, .. } => (id, *enabled),
            ContextMenuItem::Command(command) => (&mut command.id, command.enabled),
            ContextMenuItem::Submenu { items, .. } => {
                encode_commands(items, commands);
                continue;
            }
            ContextMenuItem::Separator => continue,
        };
        if enabled {
            commands.push(std::mem::replace(id, format!("link-{}", commands.len())));
        } else {
            *id = "link-disabled".into();
        }
    }
}
