use crate::session::{Bounds, Session, Target, test_error};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{
    SemanticCurrent, SemanticNode, SemanticRole, SemanticSnapshot, SemanticToggleState,
};

#[napi(string_enum = "lowercase")]
pub enum ToggleState {
    Off,
    On,
    Mixed,
}

impl From<SemanticToggleState> for ToggleState {
    fn from(state: SemanticToggleState) -> Self {
        match state {
            SemanticToggleState::Off => Self::Off,
            SemanticToggleState::On => Self::On,
            SemanticToggleState::Mixed => Self::Mixed,
        }
    }
}

#[napi(object, object_from_js = false)]
pub struct ControlRelations {
    pub labelled_by: Option<String>,
    pub error_messages: Vec<String>,
    pub description: Option<String>,
    pub keyboard_shortcut: Option<String>,
}

#[napi(object, object_from_js = false)]
pub struct ControlState {
    pub role: String,
    pub label: Option<String>,
    pub bounds: Bounds,
    pub controls: Vec<String>,
    pub id: String,
    pub children: Vec<String>,
    pub described_by: Vec<String>,
    pub relations: Option<ControlRelations>,
    pub invalid: bool,
    pub search: bool,
    pub tree_level: Option<u32>,
    pub active_descendant: Option<String>,
    pub value: Option<String>,
    pub numeric_value: Option<f64>,
    pub min_numeric_value: Option<f64>,
    pub max_numeric_value: Option<f64>,
    pub numeric_step: Option<f64>,
    pub pressed: Option<ToggleState>,
    pub popup: Option<String>,
    pub checked: Option<ToggleState>,
    pub selected: Option<bool>,
    pub current_page: bool,
    pub expanded: Option<bool>,
    pub disabled: bool,
    pub focused: bool,
    pub text_selection: Option<Vec<u32>>,
}

impl ControlState {
    pub(crate) fn from_snapshot(tree: &SemanticSnapshot, role: Option<&str>) -> Result<Vec<Self>> {
        let role = role
            .map(|name| {
                SemanticRole::from_name(name)
                    .ok_or_else(|| Error::from_reason(format!("unknown semantic role {name:?}")))
            })
            .transpose()?;
        Ok(tree
            .exposed_node_indices()
            .map(|index| &tree.nodes[index])
            .filter(|node| role.is_none_or(|role| node.role == role))
            .map(|node| Self::from_node(tree, node))
            .collect())
    }

    pub(crate) fn from_node(tree: &SemanticSnapshot, node: &SemanticNode) -> Self {
        let text = tree.input_text.get(&node.id).or_else(|| {
            let (owner, text) = tree.hosted_text.as_ref()?;
            (*owner == node.id).then_some(text)
        });
        Self {
            role: node.role.as_str().to_owned(),
            label: node.label.clone(),
            controls: node.controls.iter().map(u64::to_string).collect(),
            bounds: node.bounds.into(),
            id: node.id.to_string(),
            active_descendant: node.active_descendant.map(|id| id.to_string()),
            children: node.children.iter().map(u64::to_string).collect(),
            described_by: node.described_by.iter().map(u64::to_string).collect(),
            relations: node.relations.as_ref().map(|r| ControlRelations {
                labelled_by: r.labelled_by.map(|id| id.to_string()),
                error_messages: r.error_messages.iter().map(u64::to_string).collect(),
                description: r.description.clone(),
                keyboard_shortcut: r.keyboard_shortcut.clone(),
            }),
            invalid: node.states.invalid,
            search: node.states.search,
            tree_level: node.states.tree_level.map(|level| level as u32),
            value: node.value.clone(),
            min_numeric_value: node.min_numeric_value,
            max_numeric_value: node.max_numeric_value,
            numeric_step: node.numeric_value_step,
            pressed: node.states.pressed.map(Into::into),
            popup: node.states.popup.map(|kind| kind.as_str().to_owned()),
            numeric_value: node.numeric_value,
            checked: node.states.checked.map(Into::into),
            selected: node.states.selected,
            current_page: node.states.current == Some(SemanticCurrent::Page),
            expanded: node.states.expanded,
            disabled: node.disabled,
            focused: tree.focus == Some(node.id),
            text_selection: text.map(|text| text.selection.map(|offset| offset as u32).to_vec()),
        }
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn control(&self, target: Target) -> Result<ControlState> {
        let node = self.find(&target).map_err(test_error)?;
        Ok(ControlState::from_node(
            &self.tester.shared_snapshot(),
            &node,
        ))
    }

    /// Inspect the exposed semantic tree in source order, optionally filtering by role.
    #[napi]
    pub fn controls(&self, role: Option<String>) -> Result<Vec<ControlState>> {
        ControlState::from_snapshot(&self.tester.shared_snapshot(), role.as_deref())
    }

    /// Attach or detach the test screen reader.
    #[napi]
    pub fn set_accessibility_enabled(&mut self, enabled: bool) {
        self.tester.set_accessibility_enabled(enabled);
    }

    /// Drain explicit application announcements and polite live-region updates.
    #[napi]
    pub fn take_announcements(&mut self) -> Vec<String> {
        self.tester.take_accessibility_announcements()
    }

    /// Drain assertive live-region updates without consuming polite messages.
    #[napi]
    pub fn take_alerts(&mut self) -> Vec<String> {
        self.tester.take_accessibility_alerts()
    }
}
