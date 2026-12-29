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

/// Simulate a press where the key and code match, including physical shortcuts.
/// Use `UiEvent::key_down` for purely logical keyboard input.
pub fn key_press(name: &str, modifiers: Modifiers) -> UiEvent {
    UiEvent::Key(KeyEvent::logical(KeyPhase::Down, name, modifiers).with_code(name))
}

/// Assert that a scene contains a matching command, including retained fragments.
/// Pass `scene.commands` to inspect only the commands recorded directly in the buffer.
///
/// ```
/// use plico_renderer::{assert_draws, Scene, PaintCommand};
/// let mut scene = Scene::new();
/// scene.push_clip(&kurbo::Rect::new(0., 0., 10., 10.));
/// assert_draws!(scene, PaintCommand::PushClip { .. });
/// ```
#[macro_export]
macro_rules! assert_draws {
    ($scene:expr, $pattern:pat $(if $guard:expr)? $(, $message:literal)? $(,)?) => {
        assert!($scene.any_command(|command| matches!(command, $pattern $(if $guard)?)) $(, $message)?);
    };
}

/// A resolved paragraph using the renderer's default UI font and paint settings.
pub fn plain_paragraph(
    text: impl Into<Arc<str>>,
    font_size: f32,
    width: Option<f32>,
) -> crate::paragraph::ParagraphRequest {
    let paint = crate::style::Paint {
        text: Some(text.into()),
        font_size,
        ..Default::default()
    };
    crate::paragraph::request_from_paint(&paint, width).expect("fixture supplies text")
}

/// Render a test frame into the caller's scene, preserving text and scene caches.
/// Returns the source's node count and build and paint timings.
///
/// # Panics
/// Panics at the test call site if frame construction fails.
// Preserve the caller's source type. Creating a FrameSource vtable here
// also links unrelated hooks such as persisted_snapshot in render-only probes.
#[inline]
#[track_caller]
pub fn draw_frame(
    source: &mut (impl FrameSource + ?Sized),
    scene: &mut crate::Scene,
    text: &mut TextContext,
    size: (u32, u32),
    scale: f64,
) -> (usize, f64, f64) {
    source.render_frame(scene, text, size, scale).unwrap()
}

impl crate::EventResponse {
    /// Require the source to have consumed the dispatched input. Keep
    /// redraw, clipboard and IME effects out of this assertion.
    ///
    /// # Panics
    /// Panics at the test call site if the event was ignored.
    #[track_caller]
    pub fn assert_handled(&self) {
        assert!(self.handled, "expected the source to handle this event");
    }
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

/// A semantic control locator that survives frame and arena changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Semantic role name.
    pub role: String,
    /// Accessible label of the control.
    pub label: String,
    /// Zero-based occurrence when the label is shared by several controls.
    #[serde(default)]
    pub occurrence: Option<usize>,
}

impl Target {
    /// Expect a unique match unless an occurrence is selected with [`Self::nth`].
    pub fn new(role: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            label: label.into(),
            occurrence: None,
        }
    }

    /// Resolve one of several matching controls in document order.
    pub fn nth(mut self, index: usize) -> Self {
        self.occurrence = Some(index);
        self
    }

    /// Look up an exposed control without retaining its node id across frames.
    /// Disabled controls remain available for inspection.
    pub fn resolve<'a>(&self, tree: &'a SemanticSnapshot) -> Result<&'a SemanticNode, Error> {
        let role = SemanticRole::from_name(&self.role).ok_or_else(|| Error::UnknownRole {
            role: self.role.clone(),
        })?;
        find_by_role(tree, role, &self.label, self.occurrence)
    }
}

/// Value-only commands for a test transport. They never contain arena handles.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Prepare input without applying an action.
    Snapshot,
    /// Move the primary mouse pointer in window-logical pixels.
    PointerMove(Point),
    /// Press the primary pointer at window-logical coordinates; release separately.
    PointerDown(Point),
    /// Release the primary pointer, allowing intermediate pressed-state captures.
    PointerUp(Point),
    /// Remove the pointer from the window (clears hover and pointer queries).
    PointerLeave,
    /// Activate a semantic control by name.
    Click(Target),
    /// Primary mouse activation at the center of a named control. Unlike
    /// [`Self::Click`], this validates that hit testing reaches that control.
    PointerClick(Target),
    /// Secondary mouse activation at the center of a named control. Uses the
    /// actual hit-testing route, never translates into a primary semantic click.
    SecondaryClick(Target),
    /// Move keyboard focus to a semantic control.
    Focus(Target),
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
fn find_by_role<'a>(
    tree: &'a SemanticSnapshot,
    role: SemanticRole,
    label: &str,
    occurrence: Option<usize>,
) -> Result<&'a SemanticNode, Error> {
    match_role(tree.exposed(), role, label, occurrence)
}

/// Resolve a role and label with an optional occurrence in document order.
pub fn match_role<'a>(
    nodes: impl Iterator<Item = &'a SemanticNode>,
    role: SemanticRole,
    label: &str,
    occurrence: Option<usize>,
) -> Result<&'a SemanticNode, Error> {
    SemanticNode::match_in(nodes, role, label, occurrence).map_err(|matches| Error::Target {
        role: role.as_str().into(),
        label: label.into(),
        matches,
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
    let position = Point::center_of(bounds);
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

fn activate(
    source: &mut dyn FrameSource,
    label: &str,
    action: SemanticAction,
) -> Result<(), Error> {
    source
        .handle_semantic_action(action)
        .then_some(())
        .ok_or_else(|| Error::Rejected {
            label: label.into(),
        })
}

fn pointer_click(
    source: &mut dyn FrameSource,
    clipboard: &mut Option<&mut TestClipboard>,
    target: &Target,
    button: PointerButton,
    modifiers: Modifiers,
) -> Result<(), Error> {
    let tree = input_semantics(source)?;
    let target = target.resolve(&tree)?;
    let position = target_point(source, target, button)?;
    for phase in [PointerPhase::Move, PointerPhase::Down, PointerPhase::Up] {
        clipboard::route_event(
            source,
            clipboard,
            UiEvent::mouse_button(phase, position, button, modifiers),
        );
    }
    Ok(())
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
        Command::PointerMove(point) | Command::PointerDown(point) | Command::PointerUp(point) => {
            if !point.x.is_finite() || !point.y.is_finite() {
                return Err(Error::PointerPosition);
            }
            let point = *point;
            let phase = match command {
                Command::PointerDown(_) => PointerPhase::Down,
                Command::PointerUp(_) => PointerPhase::Up,
                _ => PointerPhase::Move,
            };
            let event = if phase == PointerPhase::Move && source.has_primary_pointer_capture() {
                UiEvent::mouse_drag(phase, point, modifiers)
            } else {
                UiEvent::mouse_button(phase, point, PointerButton::Primary, modifiers)
            };
            clipboard::route_event(source, clipboard, event);
        }
        Command::PointerLeave => {
            let event = UiEvent::mouse(PointerPhase::Leave, Point::new(0., 0.), None, 0, modifiers);
            clipboard::route_event(source, clipboard, event);
        }
        Command::SecondaryClick(target) | Command::PointerClick(target) => {
            let button = if matches!(command, Command::SecondaryClick(_)) {
                PointerButton::Secondary
            } else {
                PointerButton::Primary
            };
            pointer_click(source, clipboard, target, button, modifiers)?;
        }
        Command::Click(control) | Command::Focus(control) => {
            let target = control.resolve(&*input_semantics(source)?)?.id;
            let action = if matches!(command, Command::Click(_)) {
                SemanticAction::Click { target }
            } else {
                SemanticAction::Focus { target }
            };
            activate(source, &control.label, action)?;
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
            activate(
                source,
                label,
                SemanticAction::SetNumericValue {
                    target,
                    value: *value,
                },
            )?;
        }
        Command::SetExpanded { label, expanded } => {
            let target = find_by_role(
                &*input_semantics(source)?,
                SemanticRole::TreeItem,
                label,
                None,
            )?
            .id;
            activate(
                source,
                label,
                SemanticAction::SetExpanded {
                    target,
                    expanded: *expanded,
                },
            )?;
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
