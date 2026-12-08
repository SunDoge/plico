//! Resolve native menu paths in deterministic tests.
use super::Error;
use plico::ContextMenuItem;

fn error(message: impl Into<String>) -> Error {
    Error::Menu {
        message: message.into(),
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
