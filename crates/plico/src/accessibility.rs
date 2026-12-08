//! Declarative names, help text and validation references following MyGO's
//! ui/form.go and ui/access.go (see third_party/mygo-LICENSE).
use crate::Entity;

/// Explicit accessibility relationships for a live control.
#[derive(Default, PartialEq, Eq)]
pub struct AccessibilityRelations {
    pub labelled_by: Option<Entity>,
    pub described_by: Vec<Entity>,
    pub error_messages: Vec<Entity>,
    pub invalid: bool,
}

/// Text annotations attached directly to an accessible control.
#[derive(Default, PartialEq, Eq)]
pub struct AccessibilityMetadata {
    pub description: Option<String>,
    pub keyboard_shortcut: Option<String>,
    pub controls: Option<Entity>,
    pub set_membership: Option<(usize, usize)>,
}
