//! Translate on demand. Commands use the same scoped identity as a keyed row,
//! so an asynchronous reply never indexes a different item after reordering.
use super::{Entry, Mark, MenuItem};
use crate::Key;
use plico::{ContextMenuCommand, ContextMenuItem, MenuMark};
use std::hash::Hash;

pub(crate) fn native_items<A: Copy + Hash>(
    items: &[MenuItem<'_, A>],
) -> Option<Vec<ContextMenuItem>> {
    fn level<A: Copy + Hash>(
        items: &[MenuItem<'_, A>],
        parent: Key,
    ) -> Option<Vec<ContextMenuItem>> {
        items
            .iter()
            .map(|item| {
                if item.icon.is_some() || item.destructive {
                    return None;
                }
                Some(match item.entry {
                    Entry::Command(action) => {
                        let mut command = ContextMenuCommand::new(
                            Key::of((parent, action)).0.to_string(),
                            item.label,
                        );
                        command.enabled = !item.disabled;
                        command.mark = match item.mark {
                            None => MenuMark::None,
                            Some(Mark::Check(value)) => MenuMark::Checkbox(value.is_some()),
                            Some(Mark::Radio(value)) => MenuMark::Radio(value),
                        };
                        command.shortcut = item.shortcut.map(Into::into);
                        command.tooltip = item.tooltip.map(str::to_owned);
                        command.into()
                    }
                    Entry::Separator => ContextMenuItem::Separator,
                    Entry::Submenu(id, children, _) => {
                        if item.disabled
                            || item.mark.is_some()
                            || item.shortcut.is_some()
                            || item.tooltip.is_some()
                        {
                            return None;
                        }
                        ContextMenuItem::Submenu {
                            label: item.label.to_owned(),
                            items: level(children, Key::of((parent, id)))?,
                        }
                    }
                })
            })
            .collect()
    }
    level(items, Key::pos(0))
}

pub(crate) fn native_choice<A: Copy + Hash>(items: &[MenuItem<'_, A>], command: &str) -> Option<A> {
    fn find<A: Copy + Hash>(items: &[MenuItem<'_, A>], parent: Key, command: u64) -> Option<A> {
        items
            .iter()
            .filter(|item| !item.disabled)
            .find_map(|item| match item.entry {
                Entry::Command(action) => {
                    (Key::of((parent, action)).0 == command).then_some(action)
                }
                Entry::Submenu(id, children, _) => find(children, Key::of((parent, id)), command),
                Entry::Separator => None,
            })
    }
    find(items, Key::pos(0), command.parse().ok()?)
}
