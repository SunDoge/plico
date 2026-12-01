// Composition and raw FFmpeg pipe contracts adapted from MyGO plugins/render
// at 13a0b3e7 (MIT). Plico's engine, clock and wgpu capture are independent.
use crate::Frame;
use plico::{Theme, UiContext, VirtualClock};
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame, HostView, Source};
use snafu::Snafu;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::frame::DEFAULT_FPS;

type SharedLocalizer = std::sync::Arc<dyn plico::Localizer + Send + Sync>;

pub struct Composition<F> {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frame_count: u64,
    pub scale: f64,
    pub theme: Theme,
    /// A custom backdrop behind the view. Transparency takes precedence.
    pub background: Option<plico::Color>,
    pub preferences: plico::DisplayPreferences,
    pub motion_blur: MotionBlur,
    /// Leave the unpainted backdrop transparent for alpha-preserving exports.
    pub transparent: bool,
    localizer: Option<SharedLocalizer>,
    view: F,
}

impl<F> Composition<F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    pub fn new(width: u32, height: u32, frame_count: u64, view: F) -> Self {
        Self {
            width,
            height,
            fps: DEFAULT_FPS,
            frame_count,
            scale: 1.,
            theme: Theme::light(),
            background: None,
            preferences: Default::default(),
            motion_blur: MotionBlur::default(),
            transparent: false,
            localizer: None,
            view,
        }
    }

    pub fn fps(mut self, fps: f64) -> Self {
        self.fps = fps;
        self
    }

    pub fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Inherit this catalog in the view, its child widgets and portals.
    pub fn localized(
        mut self,
        catalog: std::sync::Arc<dyn plico::Localizer + Send + Sync>,
    ) -> Self {
        self.localizer = Some(catalog);
        self
    }

    pub fn background(mut self, color: plico::Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn preferences(mut self, preferences: plico::DisplayPreferences) -> Self {
        self.preferences = preferences;
        self
    }

    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    pub fn motion_blur(mut self, motion_blur: MotionBlur) -> Self {
        self.motion_blur = motion_blur;
        self
    }

    fn validate(&self) -> Result<Dimensions, Error> {
        if self.width == 0 || self.height == 0 || self.width > 16_384 || self.height > 16_384 {
            return Err(Error::InvalidComposition {
                message: "dimensions must be in 1..=16384 physical pixels".into(),
            });
        }
        if self.frame_count == 0 {
            return Err(Error::InvalidComposition {
                message: "a composition needs at least one frame".into(),
            });
        }
        if self.fps != 0. && !(0.01..=1000.).contains(&self.fps) {
            return Err(Error::InvalidComposition {
                message: "fps must be finite and in 0.01..=1000".into(),
            });
        }
        let (num, den) = frame_rate(self.fps);
        if frame_nanos(self.frame_count, num, den) > u128::from(u64::MAX) {
            return Err(Error::InvalidComposition {
                message: "composition duration exceeds the virtual clock range".into(),
            });
        }
        let scale = if self.scale == 0. { 1. } else { self.scale };
        if !scale.is_finite() || scale < 0. {
            return Err(Error::InvalidComposition {
                message: "scale must be finite and positive".into(),
            });
        }
        let logical_width = (f64::from(self.width) / scale).round();
        let logical_height = (f64::from(self.height) / scale).round();
        if logical_width < 1.
            || logical_height < 1.
            || logical_width > f64::from(u32::MAX)
            || logical_height > f64::from(u32::MAX)
            || (logical_width * scale).round() as u32 != self.width
            || (logical_height * scale).round() as u32 != self.height
        {
            return Err(Error::InvalidComposition {
                message: "physical dimensions must map to whole logical pixels at this scale"
                    .into(),
            });
        }
        self.motion_blur
            .validate()
            .map_err(|error| Error::InvalidComposition {
                message: error.to_string(),
            })?;
        Ok(Dimensions {
            scale,
            logical_width: logical_width as u32,
            logical_height: logical_height as u32,
        })
    }
}

pub use plico_desktop::MotionBlur;

#[cfg(all(target_os = "linux", feature = "linux-gstreamer"))]
mod gstreamer;
#[cfg(not(target_arch = "wasm32"))]
mod player;
#[cfg(not(target_arch = "wasm32"))]
pub use player::new_player;
#[cfg(windows)]
mod media_foundation;
#[cfg(any(windows, test))]
mod nv12;
mod video;
pub use video::{Codec, video};

/// Select which frames a sink receives, with optional progress callbacks.
#[derive(Default)]
pub struct FrameOptions {
    pub from: u64,
    /// Exclusive upper bound. Defaults to the composition's frame count.
    pub to: Option<u64>,
    pub progress: Option<Box<dyn FnMut(Progress)>>,
    pub cancellation: crate::Cancellation,
}

impl FrameOptions {
    pub(crate) fn span(&self, frames: u64) -> Result<std::ops::Range<u64>, Error> {
        let from = self.from;
        let to = self.to.unwrap_or(frames);
        if from >= to || to > frames {
            return Err(Error::InvalidRange { from, to, frames });
        }
        Ok(from..to)
    }
}

/// Backend that compresses and multiplexes the video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoder {
    /// Use the FFmpeg executable selected by VideoOptions.
    #[default]
    Ffmpeg,
    /// Use the platform media framework. Linux requires the linux-gstreamer feature.
    System,
}

/// Encode a frame range to a compressed video file.
#[derive(Default)]
pub struct VideoOptions {
    /// Encode every frame. Linux system encoding otherwise combines identical frames.
    pub constant_rate: bool,
    pub encoder: Encoder,
    pub frames: FrameOptions,
    pub codec: Codec,
    pub bitrate: Option<u64>,
    /// Audio encoding rate in bits/s. Defaults to 192 kbps.
    pub audio_bitrate: Option<u64>,
    pub ffmpeg: Option<PathBuf>,
    pub overwrite: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub frame: u64,
    pub done: u64,
    pub frames: u64,
    pub elapsed: Duration,
    pub renderer: Option<String>,
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("export cancelled"))]
    Cancelled,
    #[snafu(display("unsupported encoder: {message}"))]
    UnsupportedEncoder { message: String },
    #[snafu(display("invalid video format: {message}"))]
    VideoFormat { message: String },
    #[snafu(display("system encoder: {message}"))]
    SystemEncoder { message: String },
    #[snafu(display("invalid composition: {message}"))]
    InvalidComposition { message: String },
    #[snafu(display("invalid frame range {from}..{to} for {frames} frames"))]
    InvalidRange { from: u64, to: u64, frames: u64 },
    #[snafu(display("capture failed: {source}"))]
    Capture { source: plico_desktop::CaptureError },
    #[snafu(display("composition clock failed: {source}"))]
    Clock { source: plico::ClockError },
    #[snafu(display("{operation} failed for {}: {source}", path.display()))]
    Io {
        operation: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("image pattern must contain one %d or %0Nd placeholder"))]
    ImagePattern,
    #[snafu(display("image sequence files must end in .png, .jpg, or .jpeg"))]
    ImageFormat,
    #[snafu(display("JPEG quality must be in 1..=100, or zero for the default of 90"))]
    ImageQuality,
    #[snafu(display("could not start image encoder: {source}"))]
    ImageWorker { source: std::io::Error },
    #[snafu(display("encoding {} failed: {source}", path.display()))]
    ImageEncode {
        path: PathBuf,
        source: image::ImageError,
    },
    #[snafu(display("output already exists: {}", path.display()))]
    OutputExists { path: PathBuf },
    #[snafu(display("ffmpeg failed: {message}"))]
    Ffmpeg { message: String },
}

struct Dimensions {
    scale: f64,
    logical_width: u32,
    logical_height: u32,
}

struct CompositionView<F> {
    localizer: Option<SharedLocalizer>,
    frame: Frame<'static>,
    plays: Option<std::sync::Mutex<Vec<crate::audio::Play>>>,
    theme: Theme,
    view: F,
}

impl<F> HostView for CompositionView<F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    fn show(&mut self, ui: &mut UiContext<'_>) {
        let mut frame = self.frame;
        if let Some(plays) = &mut self.plays {
            plays.get_mut().unwrap().clear();
            frame.recording = Some(crate::audio::Recording::new(frame.index, plays));
        }
        if let Some(catalog) = &self.localizer {
            ui.localized(catalog.as_ref(), |ui| (self.view)(ui, frame));
        } else {
            (self.view)(ui, frame);
        }
    }

    fn theme(&self) -> Theme {
        self.theme
    }
}

#[derive(Clone, Copy)]
struct Settings {
    frame_count: u64,
    fps: f64,
    motion_blur: MotionBlur,
    width: u32,
    height: u32,
    theme: Theme,
    backdrop: Option<peniko::Color>,
    preferences: plico::DisplayPreferences,
    capture_options: CaptureOptions,
}
impl Settings {
    fn from_composition<F: FnMut(&mut UiContext<'_>, Frame)>(
        comp: &Composition<F>,
    ) -> Result<Self, Error> {
        let dimensions = comp.validate()?;
        let (num, den) = frame_rate(comp.fps);
        let mut theme = comp.theme;
        let backdrop = if comp.transparent {
            Some(peniko::Color::TRANSPARENT)
        } else {
            comp.background.map(|color| {
                let rgba = theme
                    .follow_preferences(comp.preferences)
                    .resolve_rgba(color);
                theme.surface = rgba >> 8;
                let [r, g, b, a] = rgba.to_be_bytes();
                peniko::Color::from_rgba8(r, g, b, a)
            })
        };
        Ok(Self {
            frame_count: comp.frame_count,
            fps: num as f64 / den as f64,
            motion_blur: comp.motion_blur,
            width: comp.width,
            height: comp.height,
            theme,
            backdrop,
            preferences: comp.preferences,
            capture_options: CaptureOptions {
                scale: dimensions.scale,
                settle_passes: 0,
                ..CaptureOptions::new(dimensions.logical_width, dimensions.logical_height)
            },
        })
    }

    fn source<F: FnMut(&mut UiContext<'_>, Frame)>(
        self,
        view: CompositionView<F>,
        clock: VirtualClock,
    ) -> Source<CompositionView<F>> {
        let mut source = Source::with_clock(view, clock);
        source.set_display_preferences(self.preferences);
        if let Some(backdrop) = self.backdrop {
            source.with_background(backdrop)
        } else {
            source
        }
    }
}

struct Runner<F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    cancellation: Option<crate::Cancellation>,
    settings: Settings,
    clock: VirtualClock,
    source: Source<CompositionView<F>>,
    capture: CaptureSession,
}

impl<'a, F: FnMut(&mut UiContext<'_>, Frame)> Runner<&'a mut F> {
    fn new(comp: &'a mut Composition<F>, audio: bool) -> Result<Self, Error> {
        let settings = Settings::from_composition(comp)?;
        Ok(Self::from_view(
            settings,
            &mut comp.view,
            audio,
            comp.localizer.clone(),
        ))
    }
}

impl<F> Runner<F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    fn from_view(
        settings: Settings,
        view: F,
        audio: bool,
        localizer: Option<SharedLocalizer>,
    ) -> Self {
        let clock = VirtualClock::default();
        let view = CompositionView {
            localizer,
            plays: audio.then(Default::default),
            frame: Frame::new(0, settings.frame_count, settings.fps),
            theme: settings.theme,
            view,
        };
        let source = settings.source(view, clock.clone());
        Self {
            settings,
            clock,
            source,
            cancellation: None,
            capture: CaptureSession::default(),
        }
    }

    fn render(&mut self, index: u64) -> Result<CapturedFrame, Error> {
        let offsets = self.settings.motion_blur.sample_offsets();
        let samples = offsets.len();
        if samples == 1 {
            return self.render_sample(index, 0.);
        }
        let mut sum = vec![0_u32; self.settings.width as usize * self.settings.height as usize * 4];
        for subframe in offsets {
            let frame = self.render_sample(index, subframe)?;
            for (sum, value) in sum.iter_mut().zip(frame.rgba()) {
                *sum += u32::from(*value);
            }
        }
        let half = (samples / 2) as u32;
        let pixels = sum
            .into_iter()
            .map(|value| ((value + half) / samples as u32) as u8)
            .collect();
        CapturedFrame::from_premultiplied_rgba(self.settings.width, self.settings.height, pixels)
            .map_err(|source| Error::Capture { source })
    }

    fn set_frame(&mut self, index: u64, subframe: f64) -> Result<(), Error> {
        if let Some(token) = &self.cancellation {
            token.check()?;
        }
        let frame = Frame::sampled(
            index as i64,
            self.settings.frame_count,
            self.settings.fps,
            subframe,
        );
        self.clock
            .set(frame.time())
            .map_err(|source| Error::Clock { source })?;
        self.source.update(|view| view.frame = frame);
        Ok(())
    }

    fn prepare_before(&mut self, from: u64) -> Result<(), Error> {
        for index in 0..from {
            self.prepare(index)?;
        }
        Ok(())
    }

    fn prepare(&mut self, index: u64) -> Result<(), Error> {
        self.set_frame(index, 0.)?;
        self.capture
            .prepare(&mut self.source, self.settings.capture_options)
            .map_err(|source| Error::Capture { source })?;
        Ok(())
    }

    fn render_sample(&mut self, index: u64, subframe: f64) -> Result<CapturedFrame, Error> {
        self.set_frame(index, subframe)?;
        self.capture
            .render_retained(&mut self.source, self.settings.capture_options)
            .map_err(|source| Error::Capture { source })
    }
}

pub fn frames<F>(
    comp: &mut Composition<F>,
    options: FrameOptions,
    mut consume: impl FnMut(u64, CapturedFrame) -> Result<(), Error>,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    frames_with_audio(comp, options, false, |index, frame, _| {
        consume(index, frame)
    })
}

fn frames_with_audio<F>(
    comp: &mut Composition<F>,
    mut options: FrameOptions,
    audio: bool,
    mut consume: impl FnMut(u64, CapturedFrame, &[crate::audio::Play]) -> Result<(), Error>,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    options.cancellation.check()?;
    let span = options.span(comp.frame_count)?;
    let (from, to) = (span.start, span.end);
    let started = Instant::now();
    let total = to - from;
    let mut runner = Runner::new(comp, audio)?;
    runner.cancellation = Some(options.cancellation.clone());
    runner.prepare_before(from)?;
    for index in from..to {
        let image = runner.render(index)?;
        options.cancellation.check()?;
        let plays = runner
            .source
            .view()
            .plays
            .as_ref()
            .map(|plays| plays.lock().unwrap());
        consume(index, image, plays.as_deref().map_or(&[], Vec::as_slice))?;
        if let Some(progress) = &mut options.progress {
            progress(Progress {
                frame: index,
                done: index - from + 1,
                frames: total,
                elapsed: started.elapsed(),
                renderer: runner.capture.adapter_name().map(str::to_owned),
            });
        }
    }
    options.cancellation.check()
}

pub fn still<F>(comp: &mut Composition<F>, frame: u64) -> Result<CapturedFrame, Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    let options = FrameOptions {
        from: frame,
        to: Some(frame.saturating_add(1)),
        ..FrameOptions::default()
    };
    let mut result = None;
    frames(comp, options, |_, image| {
        result = Some(image);
        Ok(())
    })?;
    result.ok_or_else(|| Error::InvalidRange {
        from: frame,
        to: frame.saturating_add(1),
        frames: comp.frame_count,
    })
}

// Rounded frame boundary on the same rational clock used by media encoders.
fn frame_nanos(index: u64, num: u64, den: u64) -> u128 {
    (u128::from(index) * u128::from(den) * 1_000_000_000 + u128::from(num) / 2) / u128::from(num)
}

fn frame_rate(fps: f64) -> (u64, u64) {
    let fps = if fps == 0. { DEFAULT_FPS } else { fps };
    if fps.fract() == 0. {
        return (fps as u64, 1);
    }
    let ntsc = (fps * 1001.).round();
    if (ntsc / 1001. - fps).abs() < 0.001 && ntsc % 1000. == 0. {
        return (ntsc as u64, 1001);
    }
    ((fps * 1000.).round() as u64, 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_dimensions_ranges_motion_blur_and_rates() {
        let mut comp = Composition::new(1920, 1080, 90, |_, _| {})
            .scale(2.)
            .fps(29.97);
        assert!(comp.validate().is_ok());
        assert_eq!(frame_rate(comp.fps), (30_000, 1001));
        comp.motion_blur.samples = 65;
        assert!(comp.validate().is_err());
    }

    #[test]
    fn preroll_builds_whole_frames_without_submissions_or_shutter_samples() {
        use std::cell::RefCell;
        let observed = RefCell::new(Vec::new());
        let mut composition = Composition::new(16, 16, 8, |cx, frame| {
            observed.borrow_mut().push(frame.exact());
            crate::layer(cx)
                .background(plico::Color::Literal(0xff9900))
                .children(|_| {});
        })
        .motion_blur(MotionBlur {
            samples: 4,
            shutter_degrees: 180.,
        });
        let mut runner = Runner::new(&mut composition, false).unwrap();
        runner.prepare_before(6).unwrap();
        // Duplicate declarations may settle layout at the same time.
        let mut unique = observed.take();
        unique.dedup();
        assert_eq!(unique, [0., 1., 2., 3., 4., 5.]);
        assert_eq!(runner.capture.last_frame_budget().unwrap().submissions, 0);
        let img = runner.render(6).unwrap();
        assert_eq!(&img.rgba()[..4], &[255, 153, 0, 255]);
        assert!(runner.capture.last_frame_budget().unwrap().submissions > 0);
        let mut samples = observed.take();
        samples.dedup();
        assert_eq!(samples, [5.625, 5.75, 5.875, 6.]);
    }
}
