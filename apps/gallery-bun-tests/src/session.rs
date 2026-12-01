use std::time::Duration;

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{SemanticNode, SemanticRole, SemanticToggleState};
use plico_runtime::testing::{Error as TesterError, Tester};

use crate::fixtures::Fixture;

// N-API's u32 conversion truncates even an ordinary five-second JS interval.
fn virtual_duration(ns: f64) -> Result<Duration> {
    const MAX_SAFE_INTEGER: f64 = ((1_u64 << 53) - 1) as f64;
    if !(0.0..=MAX_SAFE_INTEGER).contains(&ns) || ns.fract() != 0.0 {
        return Err(Error::from_reason(
            "nanoseconds must be a nonnegative safe integer",
        ));
    }
    Ok(Duration::from_nanos(ns as u64))
}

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

#[napi(object)]
pub struct Target {
    pub role: String,
    pub label: String,
    pub occurrence: Option<u32>,
}

impl Target {
    pub(crate) fn occurrence(&self) -> Option<usize> {
        self.occurrence.map(|index| index as usize)
    }
}

#[napi(object, object_from_js = false)]
pub struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl From<[f32; 4]> for Bounds {
    fn from(bounds: [f32; 4]) -> Self {
        let [left, top, right, bottom] = bounds.map(f64::from);
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

#[napi(object, object_from_js = false)]
pub struct ControlRelations {
    pub labelled_by: Option<String>,
    pub error_messages: Vec<String>,
    pub description: Option<String>,
}

#[napi(object, object_from_js = false)]
pub struct ControlState {
    pub bounds: Bounds,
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
    pub numeric_step: Option<f64>,
    pub pressed: Option<ToggleState>,
    pub popup: Option<String>,
    pub checked: Option<ToggleState>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub disabled: bool,
    pub focused: bool,
    pub text_selection: Option<Vec<u32>>,
}

#[napi]
pub struct Session {
    pub(crate) tester: Tester<Fixture>,
    #[cfg(feature = "gpu-tests")]
    pub(crate) capture: plico_desktop::CaptureSession,
}

impl Session {
    pub(crate) fn mount(fixture: Fixture) -> Result<Self> {
        Self::mount_sized(fixture, 640, 480)
    }

    pub(crate) fn mount_sized(fixture: Fixture, width: u32, height: u32) -> Result<Self> {
        let tester = Tester::new(fixture, width, height).map_err(test_error)?;
        Ok(Self {
            tester,
            #[cfg(feature = "gpu-tests")]
            capture: Default::default(),
        })
    }

    fn find(&self, target: &Target) -> std::result::Result<SemanticNode, TesterError> {
        let role =
            SemanticRole::from_name(&target.role).ok_or_else(|| TesterError::UnknownRole {
                role: target.role.clone(),
            })?;
        self.tester
            .get_by_role_at(role, &target.label, target.occurrence())
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn layout_runs(&self) -> f64 {
        self.tester.batch_stats().layout_runs as f64
    }

    #[napi]
    pub fn control(&self, target: Target) -> Result<ControlState> {
        let node = self.find(&target).map_err(test_error)?;
        let tree = self.tester.shared_snapshot();
        let text = tree.input_text.get(&node.id).or_else(|| {
            let (owner, text) = tree.hosted_text.as_ref()?;
            (*owner == node.id).then_some(text)
        });
        Ok(ControlState {
            bounds: node.bounds.into(),
            id: node.id.to_string(),
            active_descendant: node.active_descendant.map(|id| id.to_string()),
            children: node.children.iter().map(u64::to_string).collect(),
            described_by: node.described_by.iter().map(u64::to_string).collect(),
            relations: node.relations.map(|r| ControlRelations {
                labelled_by: r.labelled_by.map(|id| id.to_string()),
                error_messages: r.error_messages.iter().map(u64::to_string).collect(),
                description: r.description,
            }),
            invalid: node.states.invalid,
            search: node.states.search,
            tree_level: node.states.tree_level.map(|level| level as u32),
            value: node.value,
            numeric_step: node.numeric_value_step,
            pressed: node.states.pressed.map(Into::into),
            popup: node.states.popup.map(|kind| kind.as_str().to_owned()),
            numeric_value: node.numeric_value,
            checked: node.states.checked.map(Into::into),
            selected: node.states.selected,
            expanded: node.states.expanded,
            disabled: node.disabled,
            focused: tree.focus == Some(node.id),
            text_selection: text.map(|text| text.selection.map(|offset| offset as u32).to_vec()),
        })
    }

    #[napi]
    pub fn visible(&self, target: Target) -> Result<bool> {
        match self.find(&target) {
            Ok(node) => {
                let [left, top, right, bottom] = node.bounds;
                Ok(left < right && top < bottom)
            }
            Err(TesterError::Target { matches: 0, .. }) => Ok(false),
            Err(error) => Err(test_error(error)),
        }
    }

    #[napi]
    pub fn placed_text_bounds(&self, label: String) -> Result<Bounds> {
        let node = self
            .tester
            .placed_nodes()
            .iter()
            .find(|node| node.paint.text.as_deref() == Some(&label))
            .ok_or_else(|| Error::from_reason(format!("missing placed text {label:?}")))?;
        Ok(node.rect.into())
    }

    #[napi]
    pub fn has_text(&self, text: String) -> bool {
        self.tester.has_text(&text)
    }

    #[napi]
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        self.tester
            .resize(width, height)
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn advance(&mut self, nanoseconds: f64) -> Result<()> {
        self.tester
            .advance_frame(virtual_duration(nanoseconds)?)
            .map_err(test_error)
    }

    #[napi]
    pub fn settle(&mut self, frame_ns: Option<f64>) -> Result<()> {
        let interval = virtual_duration(frame_ns.unwrap_or(16_666_667.0))?;
        if interval.is_zero() {
            return Err(Error::from_reason("frame interval must be positive"));
        }
        self.tester
            .settle_for(120, interval)
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn frame_pending(&self) -> bool {
        self.tester.frame_pending()
    }
}

pub(crate) fn test_error(error: TesterError) -> Error {
    Error::from_reason(error.to_string())
}
