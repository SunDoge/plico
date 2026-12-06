//! Headless menu operations corresponding to MyGO ui/headless.go.
use super::*;
use crate::Adapter;
use plico::{ContextMenuItem, Engine, Entity, WidgetRole};
use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectRequest, EffectResult};

fn error(message: impl Into<String>) -> Error {
    Error::Menu {
        message: message.into(),
    }
}

fn native_items(request: &EffectRequest) -> Option<&[ContextMenuItem]> {
    match &request.payload {
        EffectPayload::ContextMenuShow(menu) => Some(&menu.items),
        _ => None,
    }
}

fn label(item: &ContextMenuItem) -> &str {
    match item {
        ContextMenuItem::Submenu { label, .. } => label,
        _ => item.as_command().map_or("-", |command| command.label),
    }
}

/// Labels visible in a native menu request, including separator markers.
pub fn native_menu_labels(items: &[ContextMenuItem]) -> Vec<String> {
    items.iter().map(|item| label(item).to_owned()).collect()
}

/// Resolve a path of menu labels to an enabled native command.
pub fn native_menu_choice(mut items: &[ContextMenuItem], path: &[&str]) -> Result<String, Error> {
    for (depth, &name) in path.iter().enumerate() {
        let item = items
            .iter()
            .find(|i| label(i) == name && !matches!(i, ContextMenuItem::Separator))
            .ok_or_else(|| error(format!("no menu item {name:?}")))?;
        let leaf = depth + 1 == path.len();
        if let ContextMenuItem::Submenu {
            items: children, ..
        } = item
        {
            if leaf {
                return Err(error(format!("{name:?} is a submenu")));
            }
            items = children;
        } else if let Some(command) = item.as_command() {
            if !command.enabled {
                return Err(error(format!("{name:?} is disabled")));
            }
            if !leaf {
                return Err(error(format!("{name:?} is not a submenu")));
            }
            return Ok(command.id.to_owned());
        }
    }
    Err(error("empty menu path"))
}

struct Row {
    entity: Entity,
    label: String,
    enabled: bool,
    submenu: bool,
}

fn rows(engine: &Engine, parent: Entity, result: &mut Vec<Row>) {
    let Some(node) = engine.node(parent) else {
        return;
    };
    if node.style.semantic_hidden || node.style.layout.display == plico::Display::None {
        return;
    }
    let separator = node.style.role == Some(WidgetRole::Separator);
    if separator || node.style.role.is_some_and(WidgetRole::is_menu_item) {
        result.push(Row {
            entity: parent,
            label: if separator {
                "-".to_owned()
            } else {
                engine
                    .accessible_name(parent)
                    .unwrap_or_default()
                    .into_owned()
            },
            enabled: !separator && !node.style.disabled,
            submenu: node.style.expanded.is_some(),
        });
    } else {
        for &child in node.children {
            rows(engine, child, result);
        }
    }
}

impl<V: HostView> Tester<V> {
    fn native_menu_index(&mut self) -> Result<Option<usize>, Error> {
        loop {
            self.effects
                .extend(std::iter::from_fn(|| self.source.take_effect()));
            let mut menus = self
                .effects
                .iter()
                .enumerate()
                .filter_map(|(index, effect)| native_items(effect).is_some().then_some(index));
            let first = menus.next();
            if let Some(previous) = first
                && menus.next().is_some()
            {
                self.finish_native_menu(previous, None)?;
            } else {
                return Ok(first);
            }
        }
    }

    fn drawn_root(&self) -> Option<(Entity, Entity)> {
        let adapter = &self.source.adapter;
        let engine = &self.source.engine;
        let root = match adapter.drawn_menu_start(engine) {
            Some(start) => adapter.modal_stack[start].0,
            None => adapter.modal_root()?,
        };
        let panel = Adapter::overlay_panel(engine, root)?;
        (engine.node(panel)?.style.role == Some(WidgetRole::Menu)).then_some((root, panel))
    }

    fn menu_click(&mut self, entity: Entity) -> Result<(), Error> {
        self.source.engine.queue_click(entity);
        self.source.request_rebuild();
        self.frame()
    }

    fn submenu_for(&self, row: Entity) -> Option<Entity> {
        let adapter = &self.source.adapter;
        let engine = &self.source.engine;
        adapter.modal_stack.iter().find_map(|&(root, opener)| {
            (opener == Some(row))
                .then(|| Adapter::overlay_panel(engine, root))
                .flatten()
        })
    }

    /// Return the active menu's top-level labels, using "-" for a separator.
    pub fn menu(&mut self) -> Result<Option<Vec<String>>, Error> {
        if let Some((_, panel)) = self.drawn_root() {
            let mut items = Vec::new();
            rows(&self.source.engine, panel, &mut items);
            return Ok(Some(items.into_iter().map(|row| row.label).collect()));
        }
        Ok(self.native_menu_index()?.and_then(|index| {
            native_items(&self.effects[index])
                .map(|items| items.iter().map(|item| label(item).to_owned()).collect())
        }))
    }

    fn finish_native_menu(&mut self, index: usize, choice: Option<String>) -> Result<(), Error> {
        let request = self.effects.remove(index).unwrap();
        self.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ContextMenuSelection(choice),
        })
    }

    /// Select an enabled command by its labels, from the top level to a leaf.
    pub fn choose_menu_item(&mut self, path: &[&str]) -> Result<(), Error> {
        if path.is_empty() {
            return Err(error("empty menu path"));
        }
        if let Some((_, mut panel)) = self.drawn_root() {
            for (depth, &name) in path.iter().enumerate() {
                let mut items = Vec::new();
                rows(&self.source.engine, panel, &mut items);
                let row = items
                    .into_iter()
                    .find(|item| item.label == name)
                    .ok_or_else(|| error(format!("no menu item {name:?}")))?;
                if !row.enabled {
                    return Err(error(format!("{name:?} is disabled")));
                }
                if depth + 1 == path.len() {
                    if row.submenu {
                        return Err(error(format!("{name:?} is a submenu")));
                    }
                    return self.menu_click(row.entity);
                }
                if !row.submenu {
                    return Err(error(format!("{name:?} is not a submenu")));
                }
                if self.submenu_for(row.entity).is_none() {
                    self.menu_click(row.entity)?;
                }
                panel = self
                    .submenu_for(row.entity)
                    .ok_or_else(|| error(format!("submenu {name:?} did not open")))?;
            }
        }
        let index = self
            .native_menu_index()?
            .ok_or_else(|| error("no menu is open"))?;
        let choice = native_menu_choice(native_items(&self.effects[index]).unwrap(), path)?;
        self.finish_native_menu(index, Some(choice))
    }

    /// Dismiss the active menu without choosing a command. Safe to repeat.
    pub fn close_menu(&mut self) -> Result<(), Error> {
        if let Some((root, _)) = self.drawn_root() {
            return self.menu_click(root);
        }
        if let Some(index) = self.native_menu_index()? {
            self.finish_native_menu(index, None)?;
        }
        Ok(())
    }
}
