//! Deterministic recording and shutter sampling. Motion blur follows MyGO
//! plugins/render at 2b2ff53d (see licenses/MyGo-MIT.txt).
use super::*;

/// Offline shutter sampling. Zero or one sample captures a single instant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MotionBlur {
    /// Number of equally weighted samples, up to 64.
    pub samples: u8,
    /// Degrees of a frame interval the shutter is open. Zero selects 180°.
    #[serde(rename = "shutter")]
    pub shutter_degrees: f64,
}

impl MotionBlur {
    /// Validate the sample count and opening angle before initializing a recorder.
    pub fn validate(self) -> Result<(), PreviewError> {
        if self.samples > 64 || !(0.0..=360.0).contains(&self.shutter_degrees) {
            return Err(PreviewError::InvalidMotionBlur);
        }
        Ok(())
    }

    /// Positions in frame units, oldest first, ending at the nominal frame.
    /// For example, two samples and a 180° shutter use -0.25 and 0.
    pub fn sample_offsets(self) -> impl ExactSizeIterator<Item = f64> {
        let count = self.samples.max(1);
        let angle = if self.shutter_degrees == 0. {
            180.
        } else {
            self.shutter_degrees
        };
        (0..count)
            .rev()
            .map(move |i| -f64::from(i) * angle / (360. * f64::from(count)))
    }

    fn expose(
        self,
        nominal: Duration,
        end: Duration,
        fps: u32,
        sums: &mut Vec<u16>,
        mut capture: impl FnMut(Duration) -> Result<CapturedFrame, PreviewError>,
    ) -> Result<CapturedFrame, PreviewError> {
        if self.samples <= 1 || nominal.is_zero() {
            return capture(nominal.min(end));
        }
        let count = u16::from(self.samples);
        let endpoint = nominal.min(end);
        let mut endpoint_weight = 1;
        for (sample, offset) in self
            .sample_offsets()
            .take(usize::from(count - 1))
            .enumerate()
        {
            let before = Duration::from_secs_f64(-offset / f64::from(fps));
            let time = nominal.saturating_sub(before);
            if time >= endpoint {
                // The scenario may end between output frames. Evaluate its final pose once.
                endpoint_weight = count - sample as u16;
                break;
            }
            let frame = capture(time)?;
            if sample == 0 {
                sums.clear();
                sums.extend(frame.rgba().iter().copied().map(u16::from));
            } else {
                for (sum, pixel) in sums.iter_mut().zip(frame.rgba()) {
                    *sum += u16::from(*pixel);
                }
            }
        }
        let last = capture(endpoint)?;
        if endpoint_weight == count {
            return Ok(last);
        }
        let (width, height) = (last.width(), last.height());
        let mut pixels = last.into_rgba();
        for (pixel, sum) in pixels.iter_mut().zip(sums.iter()) {
            *pixel = ((*sum + u16::from(*pixel) * endpoint_weight + count / 2) / count) as u8;
        }
        CapturedFrame::from_premultiplied_rgba(width, height, pixels)
            .map_err(|source| PreviewError::Capture { source })
    }
}
impl<S> PreviewScenario<S> {
    /// Sample a script at a fixed frame rate and send its premultiplied frames
    /// to a caller-owned sink. Commands run on their exact virtual timestamps.
    pub fn record_frames<V: HostView>(
        self,
        fps: u32,
        create: impl FnOnce(S) -> V,
        emit: impl FnMut(Duration, CapturedFrame) -> Result<(), PreviewError>,
    ) -> Result<(), PreviewError> {
        self.record_source_frames_in(
            &mut CaptureSession::default(),
            fps,
            |state, clock| Source::with_clock(create(state), clock),
            emit,
        )
    }

    /// The fixed-rate recorder for callers that own a renderer session or native surface.
    pub fn record_source_frames_in<F: PreviewSource>(
        self,
        session: &mut CaptureSession,
        fps: u32,
        create: impl FnOnce(S, VirtualClock) -> F,
        mut emit: impl FnMut(Duration, CapturedFrame) -> Result<(), PreviewError>,
    ) -> Result<(), PreviewError> {
        validate_fps(fps)?;
        self.motion_blur.validate()?;
        self.physical_size()?;
        let viewport = self.viewport;
        let end_ms = self
            .steps
            .iter()
            .try_fold(self.time_ms, |elapsed, step| {
                elapsed.checked_add(step.after_ms)
            })
            .ok_or_else(timeline_overflow)?;
        let last_frame = (u128::from(end_ms) * u128::from(fps)).div_ceil(1000);
        let clock = VirtualClock::default();
        let mut source = create(self.state, clock.clone());
        let mut text = TextContext::new();
        let renderer = session
            .renderer()
            .map_err(|source| PreviewError::Capture { source })?;
        crate::capture::configure_text(renderer, &mut text, viewport.scale)
            .map_err(|source| PreviewError::Capture { source })?;
        let mut steps = self.steps.into_iter().peekable();
        let mut step_time_ms = 0;
        let mut sums = Vec::new();
        for index in 0..=last_frame {
            let ns = index * 1_000_000_000 / u128::from(fps);
            let timestamp = Duration::new((ns / 1_000_000_000) as u64, (ns % 1_000_000_000) as u32);
            let end = Duration::from_millis(end_ms);
            let image = self
                .motion_blur
                .expose(timestamp, end, fps, &mut sums, |time| {
                    while let Some(step) = steps.peek() {
                        let next = step_time_ms + step.after_ms;
                        let action_time = Duration::from_millis(next);
                        if action_time > time {
                            break;
                        }
                        clock.set(action_time).map_err(clock_error)?;
                        let step = steps.next().unwrap();
                        apply_step(&mut source, &mut text, viewport, &step.command)?;
                        step_time_ms = next;
                    }
                    clock.set(time).map_err(clock_error)?;
                    let (image, _) = crate::capture::render_with_text(
                        &mut source,
                        renderer,
                        &mut text,
                        viewport.capture_options(),
                    )
                    .map_err(|source| PreviewError::Capture { source })?;
                    Ok(image)
                })?;
            emit(timestamp.min(end), image)?;
        }
        Ok(())
    }

    /// Encode a scripted recording to H.264 MP4 with the installed FFmpeg.
    /// A failed script or encoder leaves an existing destination intact.
    pub fn record_mp4<V: HostView>(
        self,
        output: impl AsRef<Path>,
        fps: u32,
        create: impl FnOnce(S) -> V,
    ) -> Result<(), PreviewError> {
        use std::io::Write;
        use std::process::{Command as Process, Stdio};
        validate_fps(fps)?;
        self.motion_blur.validate()?;
        let (width, height) = self.physical_size()?;
        let output = output.as_ref();
        let directory = output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let temporary = tempfile::Builder::new()
            .suffix(".mp4")
            .tempfile_in(directory)
            .map_err(recording_io)?;
        let mut encoder = Process::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
            ])
            .arg("-video_size")
            .arg(format!("{width}x{height}"))
            .arg("-framerate")
            .arg(fps.to_string())
            .args([
                "-i",
                "pipe:0",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "18",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(temporary.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(recording_io)?;
        let mut stdin = encoder.stdin.take().expect("FFmpeg has piped stdin");
        let result = self.record_frames(fps, create, |_, frame| {
            stdin.write_all(frame.rgba()).map_err(recording_io)
        });
        drop(stdin);
        if let Err(error) = result {
            let _ = encoder.kill();
            let _ = encoder.wait();
            return Err(error);
        }
        let status = encoder.wait().map_err(recording_io)?;
        if !status.success() {
            return Err(PreviewError::Encoder { status });
        }
        temporary
            .persist(output)
            .map_err(|error| recording_io(error.error))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortened_last_interval_captures_its_endpoint_only_once() {
        let shutter = MotionBlur {
            samples: 4,
            shutter_degrees: 360.,
        };
        let mut times = Vec::new();
        let image = shutter
            .expose(
                Duration::from_millis(100),
                Duration::from_millis(60),
                10,
                &mut Vec::new(),
                |time| {
                    times.push(time.as_millis());
                    Ok(CapturedFrame::from_premultiplied_rgba(
                        1,
                        1,
                        vec![time.as_millis() as u8; 4],
                    )
                    .unwrap())
                },
            )
            .unwrap();
        assert_eq!(times, [25, 50, 60]);
        assert_eq!(image.rgba(), &[49; 4]);
    }
}
