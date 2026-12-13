use std::time::Duration;

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::{SemanticNode, SemanticRole, SemanticSnapshot, testing::Error as TesterError};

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

    pub(crate) fn find<'a>(
        &self,
        snapshot: &'a SemanticSnapshot,
    ) -> Result<Option<&'a SemanticNode>> {
        let role = SemanticRole::from_name(&self.role)
            .ok_or_else(|| Error::from_reason(format!("unknown semantic role {:?}", self.role)))?;
        Ok(snapshot.node_by_role(role, &self.label, self.occurrence()))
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

pub(crate) fn test_error(error: TesterError) -> Error {
    Error::from_reason(error.to_string())
}
