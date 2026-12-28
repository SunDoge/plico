//! Renderer-independent native widget presentation snapshots.

use crate::platform::accessibility::SemanticRole;
use serde::{Deserialize, Serialize};

/// Optional semantic information contributed by a native widget.
/// Explicit JS/ARIA attributes remain authoritative when both are present.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetAccessibility {
    /// Native role used when the host element does not declare one.
    pub role: Option<SemanticRole>,
    /// Accessible name used when the host element does not declare one.
    pub label: Option<String>,
    /// Current textual value exposed to assistive technology.
    pub value: Option<String>,
    /// Whether every textual value associated with this widget is sensitive.
    ///
    /// The runtime suppresses both the widget value and any value authored by
    /// JavaScript when this is set. This lets custom secret controls opt into
    /// the same protection without relying on a reserved element tag.
    pub value_is_sensitive: bool,
    /// Disabled state when it cannot be inferred from the host element.
    pub disabled: Option<bool>,
    /// Text remains selectable and copyable without accepting edits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read_only: bool,
    /// This text control spans multiple lines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiline: bool,
}

pub use plico::WidgetImePurpose;

/// A widget-local candidate exclusion area and its text-input snapshot.
/// Projecting the caret into window coordinates never rebuilds the input.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct WidgetImeState {
    /// Local area which the candidate window should avoid.
    pub cursor_area: [f32; 4],
    /// Text, selection and keyboard hints, independent of widget geometry.
    #[serde(flatten)]
    pub input: plico::TextInputSnapshot,
}
