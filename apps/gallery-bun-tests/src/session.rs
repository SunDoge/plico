use std::time::Duration;

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{SemanticNode, SemanticRole};
use plico_runtime::testing::{Error as TesterError, Tester};

use crate::fixtures::Fixture;

// N-API's u32 conversion truncates even an ordinary five-second JS interval.
pub(crate) fn virtual_duration(ns: f64) -> Result<Duration> {
    const MAX_SAFE_INTEGER: f64 = ((1_u64 << 53) - 1) as f64;
    if !(0.0..=MAX_SAFE_INTEGER).contains(&ns) || ns.fract() != 0.0 {
        return Err(Error::from_reason(
            "nanoseconds must be a nonnegative safe integer",
        ));
    }
    Ok(Duration::from_nanos(ns as u64))
}

pub(crate) fn frame_interval(frame_ns: Option<f64>) -> Result<Duration> {
    let interval = virtual_duration(frame_ns.unwrap_or(16_666_667.0))?;
    if interval.is_zero() {
        return Err(Error::from_reason("frame interval must be positive"));
    }
    Ok(interval)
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
        let tester = Tester::with_clipboard(fixture, width, height).map_err(test_error)?;
        Ok(Self {
            tester,
            #[cfg(feature = "gpu-tests")]
            capture: Default::default(),
        })
    }

    pub(crate) fn find(&self, target: &Target) -> std::result::Result<SemanticNode, TesterError> {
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
        let interval = frame_interval(frame_ns)?;
        self.tester
            .settle_for(120, interval)
            .map(drop)
            .map_err(test_error)
    }

    /// Pin an accessibility target to its current retained identity.
    #[napi]
    pub fn pointer_cursor(&self) -> String {
        format!("{:?}", self.tester.pointer_cursor())
    }

    #[napi]
    pub fn motion_target(&self, target: Target) -> Result<String> {
        self.find(&target)
            .map(|node| node.id.to_string())
            .map_err(test_error)
    }

    #[napi]
    pub fn target_motion_pending(&self, id: String) -> Result<bool> {
        let id = id
            .parse::<u64>()
            .map_err(|_| Error::from_reason("invalid motion target ID"))?;
        Ok(self.tester.target_motion_pending(id))
    }

    #[napi]
    pub fn frame_pending(&self) -> bool {
        self.tester.frame_pending()
    }
}

pub(crate) fn test_error(error: TesterError) -> Error {
    Error::from_reason(error.to_string())
}
