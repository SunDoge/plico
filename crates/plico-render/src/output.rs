// Composition and raw FFmpeg pipe contracts adapted from MyGO plugins/render
// at 13a0b3e7 (MIT). Plico's engine, clock and wgpu capture are independent.
use crate::Frame;
use plico::{Theme, UiContext, VirtualClock};
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame, HostView, Source};
use std::time::Instant;

use crate::frame::DEFAULT_FPS;

mod composition;
mod options;
pub use composition::Composition;
use composition::SharedLocalizer;
pub use options::{Encoder, Error, FrameOptions, Progress, VideoOptions};

pub use plico_desktop::MotionBlur;

#[cfg(all(target_os = "linux", feature = "linux-gstreamer"))]
mod gstreamer;
#[cfg(not(target_arch = "wasm32"))]
mod player;
#[cfg(not(target_arch = "wasm32"))]
pub use player::new_player;
#[cfg(target_os = "macos")]
mod avfoundation;
#[cfg(windows)]
mod media_foundation;
#[cfg(any(windows, test))]
mod nv12;
mod video;
pub use video::{Codec, video};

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
