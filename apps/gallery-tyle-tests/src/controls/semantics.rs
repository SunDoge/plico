use super::*;

#[derive(tyle::Tyle)]
pub struct Control {
    id: String,
    active_descendant: Option<String>,
    tree_level: Option<u32>,
    popup: Option<String>,
    children: Vec<String>,
    described_by: Vec<String>,
    pressed: Option<bool>,
    pressed_mixed: bool,
    width: f64,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    numeric: Option<f64>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    step: Option<f64>,
    value: Option<String>,
    invalid: bool,
    description: Option<String>,
    anchor: Option<i64>,
    caret: Option<i64>,
    mixed: bool,
    checked: Option<bool>,
    selected: Option<bool>,
    expanded: Option<bool>,
    label: Option<String>,
    role: String,
    center_x: f64,
    center_y: f64,
    disabled: bool,
    focused: bool,
}

#[tyle::export]
pub fn inspect() -> Control {
    UI.with_borrow(|ui| {
        let t = ui.as_ref().expect("mount before inspect");
        let (role, label) = match t.view() {
            Fixture::TextInput { multiline, .. } => (
                SemanticRole::TextInput,
                if *multiline { "Notes" } else { "Message" },
            ),
            Fixture::NumberField { .. } => (SemanticRole::TextInput, "Count"),
            Fixture::DecimalField { .. } => (SemanticRole::TextInput, "Amount"),
            Fixture::Slider { .. } => (SemanticRole::Slider, "Volume"),
            Fixture::Switch { .. } => (SemanticRole::Switch, "Notifications"),
            _ => panic!("use control(role, label) on multi-control fixtures"),
        };
        snapshot(t, role, label)
    })
}

#[tyle::export]
pub fn control(role: String, label: String) -> Control {
    UI.with_borrow(|ui| {
        snapshot(
            ui.as_ref().unwrap(),
            SemanticRole::from_name(&role).expect("unknown role"),
            &label,
        )
    })
}

fn snapshot(t: &TreeTester<Fixture>, role: SemanticRole, label: &str) -> Control {
    let tree = t.semantics();
    let node = tree.expect_node(role, label);
    describe(&tree, node)
}

#[tyle::export]
pub fn controls_by_role(role: String) -> Vec<Control> {
    UI.with_borrow(|ui| {
        let tree = ui.as_ref().unwrap().semantics();
        tree.exposed_nodes()
            .into_iter()
            .filter(|n| role.is_empty() || n.role.as_str() == role)
            .map(|n| describe(&tree, n))
            .collect()
    })
}

fn describe(
    tree: &plico_renderer::SemanticSnapshot,
    node: &plico_renderer::SemanticNode,
) -> Control {
    let [left, top, right, bottom] = node.bounds.map(f64::from);
    let selection = tree.input_text.get(&node.id).map(|text| text.selection);
    Control {
        id: node.id.to_string(),
        active_descendant: node.active_descendant.map(|id| id.to_string()),
        popup: node.states.popup.map(|kind| kind.as_str().to_owned()),
        tree_level: node.states.tree_level.map(|level| level as u32),
        described_by: node.described_by.iter().map(ToString::to_string).collect(),
        children: node.children.iter().map(ToString::to_string).collect(),
        pressed: node.states.pressed.and_then(toggle),
        pressed_mixed: node.states.pressed == Some(SemanticToggleState::Mixed),
        width: right - left,
        left,
        top,
        right,
        bottom,
        numeric: node.numeric_value,
        minimum: node.min_numeric_value,
        maximum: node.max_numeric_value,
        step: node.numeric_value_step,
        value: node.value.clone(),
        invalid: node.states.invalid,
        description: node.relations.as_ref().and_then(|r| r.description.clone()),
        anchor: selection.map(|range| range[0] as i64),
        caret: selection.map(|range| range[1] as i64),
        disabled: node.disabled,
        mixed: node.states.checked == Some(SemanticToggleState::Mixed),
        checked: node.states.checked.and_then(toggle),
        selected: node.states.selected,
        expanded: node.states.expanded,
        label: node.label.clone(),
        role: node.role.as_str().into(),
        center_x: (left + right) * 0.5,
        center_y: (top + bottom) * 0.5,
        focused: tree.focus == Some(node.id),
    }
}

fn toggle(state: SemanticToggleState) -> Option<bool> {
    match state {
        SemanticToggleState::On => Some(true),
        SemanticToggleState::Off => Some(false),
        SemanticToggleState::Mixed => None,
    }
}

/// Fetch labels without materializing unrelated relations, bounds and state for every node.
#[tyle::export]
pub fn labels_by_role(role: String) -> Vec<String> {
    let role = SemanticRole::from_name(&role).expect("unknown role");
    UI.with_borrow(|ui| {
        ui.as_ref()
            .unwrap()
            .semantics()
            .exposed_nodes()
            .into_iter()
            .filter(|n| n.role == role)
            .filter_map(|n| n.label.clone())
            .collect()
    })
}

/// Build directional markers without embedding invisible controls in test sources.
#[tyle::export]
pub fn unicode_scalar(code: u32) -> String {
    char::from_u32(code)
        .expect("valid Unicode scalar")
        .to_string()
}
