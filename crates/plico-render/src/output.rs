// Composition and raw FFmpeg pipe contracts adapted from MyGO plugins/render
// at 13a0b3e7 (MIT). Plico's engine, clock and wgpu capture are independent.
use crate::Frame;
use ffmpeg_sidecar::command::FfmpegCommand;
use plico::{Theme, UiContext, VirtualClock};
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame, HostView, Source};
use snafu::Snafu;
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::frame::DEFAULT_FPS;

pub struct Composition<F> {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frame_count: u64,
    pub scale: f64,
    pub theme: Theme,
    pub motion_blur: MotionBlur,
    /// Leave the unpainted backdrop transparent for alpha-preserving exports.
    pub transparent: bool,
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
            motion_blur: MotionBlur::default(),
            transparent: false,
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
        if !self.scale.is_finite() || self.scale <= 0. {
            return Err(Error::InvalidComposition {
                message: "scale must be finite and positive".into(),
            });
        }
        let logical_width = (f64::from(self.width) / self.scale).round();
        let logical_height = (f64::from(self.height) / self.scale).round();
        if logical_width < 1.
            || logical_height < 1.
            || (logical_width * self.scale).round() as u32 != self.width
            || (logical_height * self.scale).round() as u32 != self.height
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
            logical_width: logical_width as u32,
            logical_height: logical_height as u32,
        })
    }
}

pub use plico_desktop::MotionBlur;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codec {
    #[default]
    H264,
    Vp9,
}

/// Select which frames a sink receives, with optional progress callbacks.
#[derive(Default)]
pub struct FrameOptions {
    pub from: u64,
    /// Exclusive upper bound. Defaults to the composition's frame count.
    pub to: Option<u64>,
    pub progress: Option<Box<dyn FnMut(Progress)>>,
}

/// Encode a frame range to a compressed video file.
#[derive(Default)]
pub struct VideoOptions {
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
    logical_width: u32,
    logical_height: u32,
}

struct CompositionView<'a, F> {
    frame: Frame<'static>,
    plays: Option<std::sync::Mutex<Vec<crate::audio::Play>>>,
    theme: Theme,
    view: &'a mut F,
}

impl<F> HostView for CompositionView<'_, F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    fn show(&mut self, ui: &mut UiContext<'_>) {
        let mut frame = self.frame;
        if let Some(plays) = &mut self.plays {
            plays.get_mut().unwrap().clear();
            frame.recording = Some(crate::audio::Recording::new(frame.index, plays));
        }
        (self.view)(ui, frame);
    }

    fn theme(&self) -> Theme {
        self.theme
    }
}

struct Runner<'a, F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    frame_count: u64,
    fps: f64,
    motion_blur: MotionBlur,
    clock: VirtualClock,
    source: Source<CompositionView<'a, F>>,
    capture: CaptureSession,
    capture_options: CaptureOptions,
    width: u32,
    height: u32,
}

impl<'a, F> Runner<'a, F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    fn new(comp: &'a mut Composition<F>, audio: bool) -> Result<Self, Error> {
        let dimensions = comp.validate()?;
        let clock = VirtualClock::default();
        let (numerator, denominator) = frame_rate(comp.fps);
        let fps = numerator as f64 / denominator as f64;
        let view = CompositionView {
            plays: audio.then(Default::default),
            frame: Frame::new(0, comp.frame_count, fps),
            theme: comp.theme,
            view: &mut comp.view,
        };
        let source = Source::with_clock(view, clock.clone());
        let source = if comp.transparent {
            source.with_background(peniko::Color::TRANSPARENT)
        } else {
            source
        };
        let capture_options = CaptureOptions {
            scale: comp.scale,
            settle_passes: 0,
            ..CaptureOptions::new(dimensions.logical_width, dimensions.logical_height)
        };
        Ok(Self {
            frame_count: comp.frame_count,
            fps,
            motion_blur: comp.motion_blur,
            clock,
            source,
            capture: CaptureSession::default(),
            capture_options,
            width: comp.width,
            height: comp.height,
        })
    }

    fn render(&mut self, index: u64) -> Result<CapturedFrame, Error> {
        let offsets = self.motion_blur.sample_offsets();
        let samples = offsets.len();
        if samples == 1 {
            return self.render_sample(index, 0.);
        }
        let mut sum = vec![0_u32; self.width as usize * self.height as usize * 4];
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
        CapturedFrame::from_premultiplied_rgba(self.width, self.height, pixels)
            .map_err(|source| Error::Capture { source })
    }

    fn set_frame(&mut self, index: u64, subframe: f64) -> Result<(), Error> {
        let frame = Frame::sampled(index as i64, self.frame_count, self.fps, subframe);
        self.clock
            .set(frame.time())
            .map_err(|source| Error::Clock { source })?;
        self.source.update(|view| view.frame = frame);
        Ok(())
    }

    fn prepare_before(&mut self, from: u64) -> Result<(), Error> {
        for index in 0..from {
            self.set_frame(index, 0.)?;
            self.capture
                .prepare(&mut self.source, self.capture_options)
                .map_err(|source| Error::Capture { source })?;
        }
        Ok(())
    }

    fn render_sample(&mut self, index: u64, subframe: f64) -> Result<CapturedFrame, Error> {
        self.set_frame(index, subframe)?;
        self.capture
            .render(&mut self.source, self.capture_options)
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
    let from = options.from;
    let to = options.to.unwrap_or(comp.frame_count);
    if from >= to || to > comp.frame_count {
        return Err(Error::InvalidRange {
            from,
            to,
            frames: comp.frame_count,
        });
    }
    let started = Instant::now();
    let total = to - from;
    let mut runner = Runner::new(comp, audio)?;
    runner.prepare_before(from)?;
    for index in from..to {
        let image = runner.render(index)?;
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
    Ok(())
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

pub fn video<F>(
    comp: &mut Composition<F>,
    path: impl AsRef<Path>,
    options: VideoOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    comp.validate()?;
    let path = path.as_ref();
    if path.exists() && !options.overwrite {
        return Err(Error::OutputExists {
            path: path.to_owned(),
        });
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let container = match extension.as_str() {
        "mp4" | "m4v" => "mp4",
        "webm" => "webm",
        _ => {
            return Err(Error::Ffmpeg {
                message: "video output must end in .mp4, .m4v or .webm".into(),
            });
        }
    };
    if (options.codec == Codec::Vp9) != (container == "webm") {
        return Err(Error::Ffmpeg {
            message: "H.264 requires MP4/M4V and VP9 requires WebM".into(),
        });
    }
    let directory = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(directory).map_err(|source| Error::Io {
        operation: "create video directory",
        path: directory.to_owned(),
        source,
    })?;
    let temporary = tempfile::NamedTempFile::new_in(directory)
        .map_err(|source| Error::Io {
            operation: "reserve temporary video",
            path: directory.to_owned(),
            source,
        })?
        .into_temp_path();
    let binary: OsString = options
        .ffmpeg
        .as_deref()
        .map(Path::as_os_str)
        .unwrap_or_else(|| std::ffi::OsStr::new("ffmpeg"))
        .to_owned();
    let (rate_num, rate_den) = frame_rate(comp.fps);
    let mut command = FfmpegCommand::new_with_path(binary.clone());
    command.args([
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "-s".into(),
        format!("{}x{}", comp.width, comp.height),
        "-framerate".into(),
        format!("{rate_num}/{rate_den}"),
        "-i".into(),
        "pipe:0".into(),
    ]);
    match options.codec {
        Codec::H264 => {
            command.args([
                "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p",
            ]);
            if let Some(bitrate) = options.bitrate {
                command.args(["-b:v".into(), bitrate.to_string()]);
            } else {
                command.args(["-crf", "18"]);
            }
            command.args(["-movflags", "+faststart", "-f", container]);
        }
        Codec::Vp9 => {
            command.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuv420p", "-row-mt", "1"]);
            if let Some(bitrate) = options.bitrate {
                command.args(["-b:v".into(), bitrate.to_string()]);
            } else {
                command.args(["-crf", "31", "-b:v", "0"]);
            }
            command.args(["-f", container]);
        }
    }
    command.overwrite().output(&temporary);
    let mut child = command.spawn().map_err(|source| Error::Io {
        operation: "start ffmpeg",
        path: PathBuf::from("ffmpeg"),
        source,
    })?;
    let mut stdin = child.take_stdin().ok_or_else(|| Error::Ffmpeg {
        message: "ffmpeg did not expose stdin".into(),
    })?;
    let mut stderr = child.take_stderr().ok_or_else(|| Error::Ffmpeg {
        message: "ffmpeg did not expose stderr".into(),
    })?;
    let stderr_reader = std::thread::spawn(move || {
        let mut message = String::new();
        let _ = stderr.read_to_string(&mut message);
        message
    });
    let mut soundtrack = crate::audio::Track::new(rate_num, rate_den, options.frames.from);
    let render_result = frames_with_audio(comp, options.frames, true, |index, image, plays| {
        soundtrack.write(directory, index, plays)?;

        stdin.write_all(image.rgba()).map_err(|source| Error::Io {
            operation: "write ffmpeg frame",
            path: temporary.to_path_buf(),
            source,
        })
    });
    drop(stdin);
    if render_result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|source| Error::Io {
        operation: "wait for ffmpeg",
        path: temporary.to_path_buf(),
        source,
    })?;
    let stderr = stderr_reader.join().unwrap_or_default();
    render_result?;
    if !status.success() {
        return Err(Error::Ffmpeg {
            message: stderr.trim().to_owned(),
        });
    }
    let temporary = soundtrack.mux(&binary, temporary, container, options.audio_bitrate)?;
    let published = if options.overwrite {
        temporary.persist(path)
    } else {
        temporary.persist_noclobber(path)
    };
    published.map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::OutputExists {
                path: path.to_owned(),
            }
        } else {
            Error::Io {
                operation: "publish video",
                path: path.to_owned(),
                source: error.error,
            }
        }
    })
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
