//! Project the same menu model used by hit testing and painting.
use super::*;
use crate::{
    SemanticAction, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticToggleState,
};

const MENU_ID: u64 = 1;

fn row_id(level: u32, row: usize) -> u64 {
    (u64::from(level) << 32) | (row as u64 + 2)
}

fn row_for_action(level: u32, target: u64) -> Option<usize> {
    ((target >> 32) == u64::from(level))
        .then(|| (target & u64::from(u32::MAX)).checked_sub(2))
        .flatten()
        .map(|row| row as usize)
}

struct Viewport {
    first: usize,
    visible: usize,
    size: [f32; 2],
}

fn snapshot(
    items: &[ContextMenuItem],
    submenu: bool,
    label: String,
    level: u32,
    selected: Option<usize>,
    viewport: Viewport,
) -> SemanticSnapshot {
    let [width, height] = viewport.size;
    let back = usize::from(submenu);
    let count = items.len() + back;
    let mut nodes = Vec::with_capacity(count + 1);
    let mut menu = node(
        MENU_ID,
        SemanticRole::Menu,
        Some(label),
        [0., 0., width, height],
    );
    menu.states.modal = Some(true);
    menu.children = (0..count).map(|row| row_id(level, row)).collect();
    nodes.push(menu);
    let mut top = PAD as f32;
    for row in 0..count {
        let item = row.checked_sub(back).and_then(|index| items.get(index));
        let bounds =
            if (viewport.first..viewport.first.saturating_add(viewport.visible)).contains(&row) {
                let bottom = top + height_of(item) as f32;
                let rect = [
                    4.,
                    top.min(height),
                    (width - 4.).max(4.),
                    bottom.min(height),
                ];
                top = bottom;
                rect
            } else {
                [0.; 4]
            };
        let id = row_id(level, row);
        let mut entry = match item {
            None => node(id, SemanticRole::MenuItem, Some("Back".into()), bounds),
            Some(ContextMenuItem::Separator) => node(id, SemanticRole::Separator, None, bounds),
            Some(ContextMenuItem::Submenu { label, .. }) => {
                let mut entry = node(id, SemanticRole::MenuItem, Some(label.clone()), bounds);
                entry.states.popup = Some(SemanticPopup::Menu);
                entry.states.expanded = Some(false);
                entry
            }
            Some(item) => {
                let command = item.as_command().expect("menu command");
                let role = match command.mark {
                    MenuMark::None => SemanticRole::MenuItem,
                    MenuMark::Checkbox(_) => SemanticRole::MenuItemCheckBox,
                    MenuMark::Radio(_) => SemanticRole::MenuItemRadio,
                };
                let mut entry = node(id, role, Some(command.label.to_owned()), bounds);
                entry.disabled = !command.enabled;
                entry.states.checked =
                    (command.mark != MenuMark::None).then_some(if command.mark.checked() {
                        SemanticToggleState::On
                    } else {
                        SemanticToggleState::Off
                    });
                if let Some(details) = command.details {
                    let subtitle = details.subtitle.as_deref();
                    let tooltip = details.tooltip.as_deref();
                    let description = match (subtitle, tooltip) {
                        (Some(subtitle), Some(tooltip)) => Some(format!("{subtitle}\n{tooltip}")),
                        (Some(text), None) | (None, Some(text)) => Some(text.to_owned()),
                        (None, None) => None,
                    };
                    let keyboard_shortcut = details
                        .shortcut
                        .as_ref()
                        .map(|shortcut| shortcut.label.clone());
                    if description.is_some() || keyboard_shortcut.is_some() {
                        entry.relations = Some(Box::new(plico_renderer::SemanticRelations {
                            description,
                            keyboard_shortcut,
                            ..Default::default()
                        }));
                    }
                }
                entry
            }
        };
        if entry.role != SemanticRole::Separator {
            entry.states.selected = Some(selected == Some(row));
        }
        nodes.push(entry);
    }
    SemanticSnapshot {
        nodes,
        root_children: vec![MENU_ID],
        focus: Some(selected.map_or(MENU_ID, |row| row_id(level, row))),
        ..Default::default()
    }
}

fn node(id: u64, role: SemanticRole, label: Option<String>, bounds: [f32; 4]) -> SemanticNode {
    SemanticNode {
        id,
        role,
        label,
        bounds,
        disabled: false,
        value: None,
        numeric_value: None,
        min_numeric_value: None,
        max_numeric_value: None,
        numeric_value_step: None,
        children: Vec::new(),
        controls: Vec::new(),
        described_by: Vec::new(),
        relations: None,
        active_descendant: None,
        states: Default::default(),
    }
}

impl Popup {
    pub(super) fn accessibility_actions(&mut self) -> Option<String> {
        self.shell.accessibility.prepare_frame();
        for action in self.shell.accessibility.take_actions() {
            let (target, click) = match action {
                SemanticAction::Click { target } => (target, true),
                SemanticAction::Focus { target } | SemanticAction::ScrollIntoView { target } => {
                    (target, false)
                }
                _ => continue,
            };
            let Some(row) =
                row_for_action(self.semantic_level, target).filter(|&row| self.enabled(row))
            else {
                continue;
            };
            self.reveal(row);
            if matches!(action, SemanticAction::ScrollIntoView { .. }) {
                continue;
            }
            self.pointer_selection = false;
            self.selected = Some(row);
            if click && let Some(command) = self.activate(true) {
                return Some(command);
            }
        }
        None
    }

    pub(super) fn publish_accessibility(&mut self) {
        if !self.shell.accessibility.prepare_frame() {
            self.semantic_snapshot = None;
            return;
        }
        let label = self.parent_cursors.last().and_then(|(_, row)| {
            let index = row.checked_sub(usize::from(self.levels.len() > 2))?;
            match self.levels.iter().rev().nth(1)?.get(index)? {
                ContextMenuItem::Submenu { label, .. } => Some(label.clone()),
                _ => None,
            }
        });
        let window = self.shell.window().clone();
        let size = window
            .surface_size()
            .to_logical::<f32>(window.scale_factor());
        let snapshot = snapshot(
            self.levels.last().unwrap(),
            self.back() != 0,
            label.unwrap_or_else(|| "Menu".into()),
            self.semantic_level,
            self.selected,
            Viewport {
                first: self.first,
                visible: self.visible,
                size: [size.width, size.height],
            },
        );
        if self.semantic_snapshot.as_deref() != Some(&snapshot) {
            self.semantic_snapshot = Some(Arc::new(snapshot));
            self.shell
                .accessibility
                .set_snapshot(self.semantic_snapshot.clone());
        }
        self.shell.accessibility.publish_root(window.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_menu_roles_bounds_and_focus_for_the_active_level() {
        let items = [
            ContextMenuItem::Separator,
            ContextMenuItem::Checkbox {
                id: "grid".into(),
                label: "Grid".into(),
                checked: false,
                enabled: false,
            },
            ContextMenuItem::Submenu {
                label: "Format".into(),
                items: Vec::new(),
            },
        ];
        let tree = snapshot(
            &items,
            true,
            "View".into(),
            4,
            Some(3),
            Viewport {
                first: 1,
                visible: 2,
                size: [160., 90.],
            },
        );
        assert_eq!(tree.nodes[0].role, SemanticRole::Menu);
        assert_eq!(tree.nodes[0].states.modal, Some(true));
        assert_eq!(
            tree.nodes[0].children,
            (0..4).map(|row| row_id(4, row)).collect::<Vec<_>>()
        );
        assert_eq!(tree.nodes[1].label.as_deref(), Some("Back"));
        assert_eq!(tree.nodes[2].role, SemanticRole::Separator);
        assert_eq!(tree.nodes[3].role, SemanticRole::MenuItemCheckBox);
        assert_eq!(tree.nodes[3].states.checked, Some(SemanticToggleState::Off));
        assert!(tree.nodes[3].disabled);
        assert_eq!(tree.nodes[3].bounds, [4., 11., 156., 43.]);
        assert_eq!(tree.nodes[4].states.popup, Some(SemanticPopup::Menu));
        assert_eq!(tree.nodes[4].bounds, [0.; 4]);
        assert_eq!(tree.focus, Some(row_id(4, 3)));
        assert_eq!(row_for_action(4, tree.focus.unwrap()), Some(3));
        assert_eq!(row_for_action(5, tree.focus.unwrap()), None);
        assert_eq!(row_for_action(4, MENU_ID), None);
    }

    #[test]
    fn annotated_native_radio_preserves_its_name_state_and_keyboard_description() {
        let item = crate::effect::ContextMenuCommand::new("fit", "Fit")
            .mark(MenuMark::Radio(true))
            .enabled(false)
            .subtitle("Fit the page")
            .tooltip("Keep the aspect ratio")
            .shortcut(crate::effect::MenuShortcut {
                label: "Ctrl+1".into(),
                key: Some("1".into()),
                control: true,
                alt: false,
                shift: false,
                meta: false,
            });
        let tree = snapshot(
            &[item.into()],
            false,
            "View".into(),
            1,
            None,
            Viewport {
                first: 0,
                visible: 1,
                size: [180., 60.],
            },
        );
        let entry = &tree.nodes[1];
        assert_eq!(entry.role, SemanticRole::MenuItemRadio);
        assert_eq!(entry.label.as_deref(), Some("Fit"));
        assert!(entry.disabled);
        assert_eq!(entry.states.checked, Some(SemanticToggleState::On));
        let relations = entry.relations.as_ref().unwrap();
        assert_eq!(
            relations.description.as_deref(),
            Some("Fit the page\nKeep the aspect ratio")
        );
        assert_eq!(relations.keyboard_shortcut.as_deref(), Some("Ctrl+1"));
        assert_eq!(
            entry.bounds[3] - entry.bounds[1],
            (ROW + SUBTITLE_HEIGHT) as f32
        );
    }
}
