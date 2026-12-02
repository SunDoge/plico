use super::{Error, failed, unsupported};
use gst::prelude::*;
use gstreamer as gst;
use std::path::Path;

pub(super) struct Pipeline {
    pipeline: gst::Pipeline,
    bus: gst::Bus,
}
impl Pipeline {
    pub fn new(desc: &str) -> Result<Self, Error> {
        let pipeline = gst::parse::launch(desc)
            .map_err(failed)?
            .downcast::<gst::Pipeline>()
            .map_err(|_| failed("expected a GStreamer pipeline"))?;
        let bus = pipeline
            .bus()
            .ok_or_else(|| failed("pipeline has no bus"))?;
        Ok(Self { pipeline, bus })
    }
    pub fn element(&self, name: &str) -> Result<gst::Element, Error> {
        self.pipeline
            .by_name(name)
            .ok_or_else(|| failed(format!("pipeline has no {name} element")))
    }
    pub fn location(&self, name: &str, path: &Path) -> Result<(), Error> {
        self.element(name)?.set_property("location", path);
        Ok(())
    }
    pub fn start(&self) -> Result<(), Error> {
        self.pipeline
            .set_state(gst::State::Playing)
            .map_err(failed)?;
        Ok(())
    }
    pub fn next(&self, timeout: Option<gst::ClockTime>) -> Result<bool, Error> {
        let msg = self
            .bus
            .timed_pop_filtered(timeout, &[gst::MessageType::Error, gst::MessageType::Eos]);
        match msg.as_ref().map(|m| m.view()) {
            Some(gst::MessageView::Error(e)) => Err(failed(format!(
                "{}: {}",
                e.src().map(|s| s.name().to_string()).unwrap_or_default(),
                e.error()
            ))),
            Some(gst::MessageView::Eos(_)) => Ok(true),
            _ => Ok(false),
        }
    }
    pub fn finish(&self) -> Result<(), Error> {
        if self.next(None)? {
            Ok(())
        } else {
            Err(failed(
                "GStreamer closed its bus before reaching the end of the stream",
            ))
        }
    }
}
impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

pub(super) fn require(name: &str) -> Result<(), Error> {
    if gst::ElementFactory::find(name).is_some() {
        Ok(())
    } else {
        Err(unsupported(format!("missing GStreamer plugin {name}")))
    }
}
