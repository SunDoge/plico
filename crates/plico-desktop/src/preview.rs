//! Repeatable application previews: typed fixture state, scripted input, virtual time.
mod recording;
use crate::{CaptureOptions, CaptureSession, CapturedFrame, HostView, Source};
use plico::{ClockError, VirtualClock};
use plico_renderer::{FrameSource, TextContext};
use plico_runtime::testing::{Command, dispatch};
pub use recording::MotionBlur;
use serde::{Deserialize, Serialize};
use snafu::Snafu;
use std::{path::Path, time::Duration};

#[derive(Debug, Snafu)]
pub enum PreviewError {
    #[snafu(display("cannot read preview scenario: {source}"))]
    Io { source: std::io::Error },
    #[snafu(display("invalid preview scenario: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("unsupported preview scenario version {version}"))]
    Version { version: u32 },
    #[snafu(display("preview input or declaration failed: {source}"))]
    Input {
        source: plico_runtime::testing::Error,
    },
    #[snafu(display("preview capture failed: {source}"))]
    Capture { source: crate::CaptureError },
    #[snafu(display("recording FPS must be between 1 and 120, got {fps}"))]
    RecordingFps { fps: u32 },
    #[snafu(display(
        "motion blur requires 0–64 samples and a finite shutter angle of 0–360 degrees"
    ))]
    InvalidMotionBlur,
    #[snafu(display("recording output failed: {source}"))]
    RecordingIo { source: std::io::Error },
    #[snafu(display("FFmpeg recording failed with {status}"))]
    Encoder { status: std::process::ExitStatus },
}
/// App-defined fixture data. `S` can be the app itself or a small configuration
/// used to construct it; runtime handles and credentials need not be serialized.
#[derive(Debug, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    bound(deserialize = "S: Deserialize<'de> + Default")
)]
pub struct PreviewScenario<S> {
    #[serde(default = "version")]
    pub version: u32,
    #[serde(default)]
    pub viewport: PreviewViewport,
    #[serde(default)]
    pub state: S,
    #[serde(default)]
    pub steps: Vec<PreviewStep>,
    /// Advance by this duration after the last action, without sleeping.
    #[serde(default)]
    pub time_ms: u64,
    /// Shutter sampling for offline recordings. Single-image previews use the exact requested time.
    #[serde(default)]
    pub motion_blur: MotionBlur,
}
fn version() -> u32 {
    1
}
impl<S: Default> Default for PreviewScenario<S> {
    fn default() -> Self {
        Self {
            version: 1,
            viewport: Default::default(),
            state: S::default(),
            steps: vec![],
            time_ms: 0,
            motion_blur: MotionBlur::default(),
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreviewViewport {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}
impl PreviewViewport {
    pub(crate) fn capture_options(self) -> CaptureOptions {
        CaptureOptions {
            scale: self.scale,
            ..CaptureOptions::new(self.width, self.height)
        }
    }
}

impl Default for PreviewViewport {
    fn default() -> Self {
        Self {
            width: 1120,
            height: 820,
            scale: 1.,
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewStep {
    #[serde(default)]
    pub after_ms: u64,
    pub command: Command,
}
impl<S: serde::de::DeserializeOwned + Default> PreviewScenario<S> {
    /// Fixture asset paths are interpreted by the application's factory. The
    /// factory chooses whether they are project-relative or scenario-relative.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, PreviewError> {
        let bytes = std::fs::read(path).map_err(|source| PreviewError::Io { source })?;
        serde_json::from_slice(&bytes).map_err(|source| PreviewError::Json { source })
    }
}
/// A statically linked UI source, optionally hosting a native widget surface.
pub trait PreviewSource: FrameSource {
    type View: HostView;
    fn ui_source(&mut self) -> &mut Source<Self::View>;
}
impl<V: HostView> PreviewSource for Source<V> {
    type View = V;
    fn ui_source(&mut self) -> &mut Source<V> {
        self
    }
}
impl<V: HostView, W: plico_renderer::Widget> PreviewSource for plico_runtime::SurfaceSource<V, W> {
    type View = V;
    fn ui_source(&mut self) -> &mut Source<V> {
        &mut self.source
    }
}
impl<S> PreviewScenario<S> {
    pub fn render<V: HostView>(
        self,
        create: impl FnOnce(S) -> V,
    ) -> Result<CapturedFrame, PreviewError> {
        self.render_in(&mut CaptureSession::default(), create)
    }

    /// Render a `plico-tree` view into an offscreen PNG-ready [`CapturedFrame`].
    pub fn render_tree<V: plico_tree::TreeView>(
        self,
        create: impl FnOnce(S) -> V,
    ) -> Result<CapturedFrame, PreviewError> {
        self.render_tree_in(&mut CaptureSession::default(), create)
    }

    /// Render a `plico-tree` view reusing an existing GPU [`CaptureSession`].
    pub fn render_tree_in<V: plico_tree::TreeView>(
        self,
        session: &mut CaptureSession,
        create: impl FnOnce(S) -> V,
    ) -> Result<CapturedFrame, PreviewError> {
        self.physical_size()?;
        let v = self.viewport;
        let clock = VirtualClock::default();
        let mut source = plico_tree::TreeSource::with_clock(create(self.state), clock.clone());
        source.set_semantics_enabled(!self.steps.is_empty());
        let mut text = TextContext::new();
        let renderer = session
            .renderer()
            .map_err(|source| PreviewError::Capture { source })?;
        crate::capture::configure_text(renderer, &mut text, v.scale)
            .map_err(|source| PreviewError::Capture { source })?;
        source.build_frame(&mut text, v.width, v.height);
        for step in self.steps {
            clock
                .advance(Duration::from_millis(step.after_ms))
                .map_err(clock_error)?;
            source.build_frame(&mut text, v.width, v.height);
            dispatch(&mut source, &mut text, &step.command)
                .map_err(|source| PreviewError::Input { source })?;
        }
        clock
            .advance(Duration::from_millis(self.time_ms))
            .map_err(clock_error)?;
        crate::capture::render_with_text(&mut source, renderer, &mut text, v.capture_options())
            .map(|(image, _)| image)
            .map_err(|source| PreviewError::Capture { source })
    }

    /// Native surfaces use the supplied clock when constructing their source.
    /// Scripted commands target Plico controls; native widget internals remain
    /// the widget's own testing contract.
    pub fn render_source<F: PreviewSource>(
        self,
        create: impl FnOnce(S, VirtualClock) -> F,
    ) -> Result<CapturedFrame, PreviewError> {
        self.render_source_in(&mut CaptureSession::default(), create)
    }

    pub fn render_in<V: HostView>(
        self,
        session: &mut CaptureSession,
        create: impl FnOnce(S) -> V,
    ) -> Result<CapturedFrame, PreviewError> {
        self.render_source_in(session, |state, clock| {
            Source::with_clock(create(state), clock)
        })
    }
    pub fn render_source_in<F: PreviewSource>(
        self,
        session: &mut CaptureSession,
        create: impl FnOnce(S, VirtualClock) -> F,
    ) -> Result<CapturedFrame, PreviewError> {
        self.physical_size()?;
        let v = self.viewport;
        let clock = VirtualClock::default();
        let mut source = create(self.state, clock.clone());
        let mut text = TextContext::new();
        let renderer = session
            .renderer()
            .map_err(|source| PreviewError::Capture { source })?;
        crate::capture::configure_text(renderer, &mut text, v.scale)
            .map_err(|source| PreviewError::Capture { source })?;
        build_input_frame(&mut source, &mut text, v)?;
        for step in self.steps {
            clock
                .advance(Duration::from_millis(step.after_ms))
                .map_err(clock_error)?;
            apply_step(&mut source, &mut text, v, &step.command)?;
        }
        clock
            .advance(Duration::from_millis(self.time_ms))
            .map_err(clock_error)?;
        build_input_frame(&mut source, &mut text, v)?;
        crate::capture::render_with_text(&mut source, renderer, &mut text, v.capture_options())
            .map(|(image, _)| image)
            .map_err(|source| PreviewError::Capture { source })
    }
    fn physical_size(&self) -> Result<(u32, u32), PreviewError> {
        if self.version != 1 {
            return Err(PreviewError::Version {
                version: self.version,
            });
        }
        let v = self.viewport;
        if v.width == 0
            || v.height == 0
            || !v.scale.is_finite()
            || v.scale <= 0.
            || v.width as f64 * v.scale > 8192.
            || v.height as f64 * v.scale > 8192.
        {
            return Err(PreviewError::Capture {
                source: crate::CaptureError::InvalidOptions,
            });
        }
        crate::capture::dimensions(v.width, v.height, v.scale)
            .map_err(|source| PreviewError::Capture { source })
    }
}

fn validate_fps(fps: u32) -> Result<(), PreviewError> {
    if !(1..=120).contains(&fps) {
        return Err(PreviewError::RecordingFps { fps });
    }
    Ok(())
}

fn recording_io(source: std::io::Error) -> PreviewError {
    PreviewError::RecordingIo { source }
}

fn clock_error(_: ClockError) -> PreviewError {
    timeline_overflow()
}

fn timeline_overflow() -> PreviewError {
    PreviewError::Input {
        source: plico_runtime::testing::Error::Clock,
    }
}

fn build_input_frame<F: PreviewSource>(
    source: &mut F,
    text: &mut TextContext,
    viewport: PreviewViewport,
) -> Result<(), PreviewError> {
    source
        .ui_source()
        .prepare_layout(text, (viewport.width, viewport.height))
        .map_err(|error| PreviewError::Input {
            source: plico_runtime::testing::Error::Declaration {
                message: error.to_string(),
            },
        })?;
    Ok(())
}

fn apply_step<F: PreviewSource>(
    source: &mut F,
    text: &mut TextContext,
    viewport: PreviewViewport,
    command: &Command,
) -> Result<(), PreviewError> {
    build_input_frame(source, text, viewport)?;
    dispatch(source.ui_source(), text, command).map_err(|source| PreviewError::Input { source })?;
    build_input_frame(source, text, viewport)
}
