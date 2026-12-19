//! Deterministic input and test fixtures for any frame source.
mod clipboard;
mod error;
mod menu;

pub use clipboard::TestClipboard;
pub use error::Error;
pub use menu::{native_menu_choice, native_menu_labels};

use crate::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerPhase, SemanticAction,
    SemanticNode, SemanticRole, SemanticSnapshot, TextContext, UiEvent,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Render a test frame into the caller's scene, preserving text and scene caches.
/// Returns the source's node count and build and paint timings.
///
/// # Panics
/// Panics at the test call site if frame construction fails.
#[track_caller]
pub fn draw_frame(
    source: &mut dyn FrameSource,
    scene: &mut crate::Scene,
    text: &mut TextContext,
    size: (u32, u32),
    scale: f64,
) -> (usize, f64, f64) {
    source.render_frame(scene, text, size, scale).unwrap()
}

impl SemanticSnapshot {
    /// Require exactly one exposed node with this role and label.
    ///
    /// # Panics
    /// Panics at the test call site for missing or ambiguous nodes.
    #[track_caller]
    pub fn expect_node(&self, role: SemanticRole, label: &str) -> &SemanticNode {
        self.node_by_role(role, label, None)
            .unwrap_or_else(|| panic!("expected one exposed {role:?} named {label:?}"))
    }

    /// Require no exposed node with this role and label, including duplicate matches.
    ///
    /// # Panics
    /// Panics at the test call site if even one matching node is present.
    #[track_caller]
    pub fn expect_absent(&self, role: SemanticRole, label: &str) {
        if let Some(node) = self.node_by_role(role, label, Some(0)) {
            panic!(
                "unexpected exposed {role:?} named {label:?} (node {})",
                node.id
            );
        }
    }
}

/// Value-only commands for a test transport. They never contain arena handles.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Prepare input without applying an action.
    Snapshot,
    /// Move the primary mouse pointer in window-logical pixels.
    PointerMove {
        /// Horizontal position in logical pixels.
        x: f64,
        /// Vertical position in logical pixels.
        y: f64,
    },
    /// Press the primary pointer at window-logical coordinates; release separately.
    PointerDown {
        /// Horizontal position in logical pixels.
        x: f64,
        /// Vertical position in logical pixels.
        y: f64,
    },
    /// Release the primary pointer, allowing intermediate pressed-state captures.
    PointerUp {
        /// Horizontal position in logical pixels.
        x: f64,
        /// Vertical position in logical pixels.
        y: f64,
    },
    /// Remove the pointer from the window (clears hover and pointer queries).
    PointerLeave,
    /// Activate a semantic control by name.
    Click {
        /// Semantic role name.
        role: String,
        /// Accessible label of the control.
        label: String,
        #[serde(default)]
        /// Zero-based occurrence when the label is shared by several controls.
        occurrence: Option<usize>,
    },
    /// Primary mouse activation at the center of a named control. Unlike
    /// [`Self::Click`], this validates that hit testing reaches that control.
    PointerClick {
        /// Semantic role name.
        role: String,
        /// Accessible label of the control.
        label: String,
        #[serde(default)]
        /// Zero-based occurrence when the label is shared by several controls.
        occurrence: Option<usize>,
    },
    /// Secondary mouse activation at the center of a named control. Uses the
    /// actual hit-testing route, never translates into a primary semantic click.
    SecondaryClick {
        /// Semantic role name.
        role: String,
        /// Accessible label of the control.
        label: String,
        #[serde(default)]
        /// Zero-based occurrence when the label is shared by several controls.
        occurrence: Option<usize>,
    },
    /// Move keyboard focus to a semantic control.
    Focus {
        /// Semantic role name.
        role: String,
        /// Accessible label of the control.
        label: String,
        #[serde(default)]
        /// Zero-based occurrence when the label is shared by several controls.
        occurrence: Option<usize>,
    },
    /// Set a numeric control value.
    SetValue {
        /// Accessible label of the control.
        label: String,
        /// Requested numeric value.
        value: f64,
    },
    /// Expand or collapse a tree item.
    SetExpanded {
        /// Accessible label of the control.
        label: String,
        /// Requested expansion state.
        expanded: bool,
    },
    /// Send committed text to the focused control.
    Text {
        /// Text to insert.
        text: String,
    },
    /// Press and release a logical key.
    Key {
        /// Logical key name.
        key: String,
    },
    /// Full keyboard input for combinations, physical codes and repeat tests.
    KeyEvent {
        /// Keyboard event including the modifier mask and phase.
        event: KeyEvent,
    },
}
fn find_target<'a>(
    tree: &'a SemanticSnapshot,
    role: &str,
    label: &str,
    occurrence: Option<usize>,
) -> Result<&'a SemanticNode, Error> {
    let role =
        SemanticRole::from_name(role).ok_or_else(|| Error::UnknownRole { role: role.into() })?;
    find_by_role(tree, role, label, occurrence)
}

fn find_by_role<'a>(
    tree: &'a SemanticSnapshot,
    role: SemanticRole,
    label: &str,
    occurrence: Option<usize>,
) -> Result<&'a SemanticNode, Error> {
    match_role(tree.exposed_nodes().into_iter(), role, label, occurrence)
}

/// Resolve a role and label with an optional occurrence in document order.
pub fn match_role<'a>(
    nodes: impl Iterator<Item = &'a SemanticNode>,
    role: SemanticRole,
    label: &str,
    occurrence: Option<usize>,
) -> Result<&'a SemanticNode, Error> {
    let mut matches =
        nodes.filter(|node| node.role == role && node.label.as_deref() == Some(label));
    let mut count = 0;
    let mut first = None;
    for node in &mut matches {
        if occurrence == Some(count) {
            return Ok(node);
        }
        first.get_or_insert(node);
        count += 1;
    }
    if let Some(node) = first
        && occurrence.is_none()
        && count == 1
    {
        return Ok(node);
    }
    Err(Error::Target {
        role: role.as_str().into(),
        label: label.into(),
        matches: count,
    })
}

fn input_semantics(source: &dyn FrameSource) -> Result<Arc<SemanticSnapshot>, Error> {
    source.input_semantics().ok_or_else(|| Error::Declaration {
        message: "a laid-out semantic snapshot is required to find the input target".into(),
    })
}

/// Resolve a semantic control center and validate the pointer hit.
pub fn target_point(
    source: &dyn FrameSource,
    node: &SemanticNode,
    button: PointerButton,
) -> Result<Point, Error> {
    let bounds = node.bounds;
    let position = Point {
        x: (f64::from(bounds[0]) + f64::from(bounds[2])) / 2.,
        y: (f64::from(bounds[1]) + f64::from(bounds[3])) / 2.,
    };
    let valid_bounds = bounds.iter().all(|value| value.is_finite())
        && bounds[2] > bounds[0]
        && bounds[3] > bounds[1];
    let hit = valid_bounds
        .then(|| source.pointer_target(position, button))
        .flatten();
    if !hit.is_some_and(|(hit, owner)| hit == node.id || owner == Some(node.id)) {
        return Err(Error::PointerTarget {
            role: node.role.as_str().into(),
            label: node.label.clone().unwrap_or_default(),
            x: position.x,
            y: position.y,
            hit: hit.map(|(hit, _)| hit),
        });
    }
    Ok(position)
}

fn pointer_click(
    source: &mut dyn FrameSource,
    clipboard: &mut Option<&mut TestClipboard>,
    role: &str,
    label: &str,
    occurrence: Option<usize>,
    button: PointerButton,
    modifiers: Modifiers,
) -> Result<(), Error> {
    let tree = input_semantics(source)?;
    let target = find_target(&tree, role, label, occurrence)?;
    let position = target_point(source, target, button)?;
    let buttons = match button {
        PointerButton::Primary => 1,
        PointerButton::Secondary => 2,
        _ => 0,
    };
    for (phase, button, buttons) in [
        (PointerPhase::Move, None, 0),
        (PointerPhase::Down, Some(button), buttons),
        (PointerPhase::Up, Some(button), 0),
    ] {
        clipboard::route_event(
            source,
            clipboard,
            mouse_event(phase, position, button, buttons, modifiers),
        );
    }
    Ok(())
}

fn mouse_event(
    phase: PointerPhase,
    position: Point,
    button: Option<PointerButton>,
    buttons: u32,
    modifiers: Modifiers,
) -> UiEvent {
    UiEvent::mouse(phase, position, button, buttons, modifiers)
}

/// Apply a shared command to an existing source, including the development host.
/// The caller builds the resulting frame and owns transport/serialization.
pub fn dispatch(
    source: &mut dyn FrameSource,
    text: &mut TextContext,
    command: &Command,
) -> Result<(), Error> {
    dispatch_with_modifiers(source, text, command, Modifiers::empty())
}

/// Apply a script command with modifiers attached to synthetic pointer events.
pub fn dispatch_with_modifiers(
    source: &mut dyn FrameSource,
    text: &mut TextContext,
    command: &Command,
    modifiers: Modifiers,
) -> Result<(), Error> {
    dispatch_with_pointer_modifiers(source, text, command, modifiers, &mut None)
}

fn dispatch_with_pointer_modifiers(
    source: &mut dyn FrameSource,
    text: &mut TextContext,
    command: &Command,
    modifiers: Modifiers,
    clipboard: &mut Option<&mut TestClipboard>,
) -> Result<(), Error> {
    source
        .prepare_for_event(text)
        .map_err(|error| Error::Declaration {
            message: error.to_string(),
        })?;
    match command {
        Command::Snapshot => {}
        Command::PointerMove { x, y }
        | Command::PointerDown { x, y }
        | Command::PointerUp { x, y } => {
            if !x.is_finite() || !y.is_finite() {
                return Err(Error::PointerPosition);
            }
            let (phase, button, buttons) = match command {
                Command::PointerMove { .. } => (
                    PointerPhase::Move,
                    None,
                    u32::from(source.has_primary_pointer_capture()),
                ),
                Command::PointerDown { .. } => {
                    (PointerPhase::Down, Some(PointerButton::Primary), 1)
                }
                _ => (PointerPhase::Up, Some(PointerButton::Primary), 0),
            };
            let event = mouse_event(phase, Point { x: *x, y: *y }, button, buttons, modifiers);
            clipboard::route_event(source, clipboard, event);
        }
        Command::PointerLeave => {
            let event = mouse_event(
                PointerPhase::Leave,
                Point { x: 0., y: 0. },
                None,
                0,
                modifiers,
            );
            clipboard::route_event(source, clipboard, event);
        }
        Command::SecondaryClick {
            role,
            label,
            occurrence,
        }
        | Command::PointerClick {
            role,
            label,
            occurrence,
        } => {
            let button = if matches!(command, Command::SecondaryClick { .. }) {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            };
            pointer_click(
                source,
                clipboard,
                role,
                label,
                *occurrence,
                button,
                modifiers,
            )?;
        }
        Command::Click {
            role,
            label,
            occurrence,
        }
        | Command::Focus {
            role,
            label,
            occurrence,
        } => {
            let target = find_target(&*input_semantics(source)?, role, label, *occurrence)?.id;
            let action = if matches!(command, Command::Click { .. }) {
                SemanticAction::Click { target }
            } else {
                SemanticAction::Focus { target }
            };
            if !source.handle_semantic_action(action) {
                return Err(Error::Rejected {
                    label: label.clone(),
                });
            }
        }
        Command::SetValue { label, value } => {
            let tree = input_semantics(source)?;
            let mut target = find_by_role(&tree, SemanticRole::Slider, label, None);
            for role in [SemanticRole::Separator, SemanticRole::SpinButton] {
                if !matches!(target, Err(Error::Target { matches: 0, .. })) {
                    break;
                }
                target = find_by_role(&tree, role, label, None);
            }
            let target = target?.id;
            if !source.handle_semantic_action(SemanticAction::SetNumericValue {
                target,
                value: *value,
            }) {
                return Err(Error::Rejected {
                    label: label.clone(),
                });
            }
        }
        Command::SetExpanded { label, expanded } => {
            let target = find_target(&*input_semantics(source)?, "treeitem", label, None)?.id;
            if !source.handle_semantic_action(SemanticAction::SetExpanded {
                target,
                expanded: *expanded,
            }) {
                return Err(Error::Rejected {
                    label: label.clone(),
                });
            }
        }
        Command::Text { text } => {
            clipboard::route_event(source, clipboard, UiEvent::TextInput(text.clone()));
        }
        Command::KeyEvent { event } => {
            clipboard::route_event(source, clipboard, UiEvent::Key(event.clone()));
        }
        Command::Key { key } => {
            for phase in [KeyPhase::Down, KeyPhase::Up] {
                clipboard::route_event(
                    source,
                    clipboard,
                    UiEvent::Key(KeyEvent::logical(phase, key.clone(), Modifiers::empty())),
                );
            }
        }
    }
    Ok(())
}
