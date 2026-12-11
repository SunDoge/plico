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

    /// Blend same-sized captures using premultiplied RGBA and integer rounding.
    /// The last sample carries any weight left by a shortened shutter.
    #[doc(hidden)]
    pub fn blend_ending_at<T, E>(
        self,
        earlier: impl Iterator<Item = T>,
        endpoint: T,
        sums: &mut Vec<u16>,
        mut capture: impl FnMut(T) -> Result<CapturedFrame, E>,
    ) -> Result<CapturedFrame, E> {
        let count = u16::from(self.samples.max(1));
        let mut weight = count;
        sums.clear();
        for sample in earlier.take(usize::from(count - 1)) {
            let frame = capture(sample)?;
            if weight == count {
                sums.extend(frame.rgba().iter().copied().map(u16::from));
            } else {
                debug_assert_eq!(sums.len(), frame.rgba().len());
                for (sum, pixel) in sums.iter_mut().zip(frame.rgba()) {
                    *sum += u16::from(*pixel);
                }
            }
            weight -= 1;
        }
        let mut last = capture(endpoint)?;
        if weight < count {
            debug_assert_eq!(sums.len(), last.rgba().len());
            for (pixel, sum) in last.rgba_mut().iter_mut().zip(sums) {
                *pixel = ((*sum + u16::from(*pixel) * weight + count / 2) / count) as u8;
            }
        }
        Ok(last)
    }

    fn expose(
        self,
        nominal: Duration,
        end: Duration,
        fps: u32,
        sums: &mut Vec<u16>,
        capture: impl FnMut(Duration) -> Result<CapturedFrame, PreviewError>,
    ) -> Result<CapturedFrame, PreviewError> {
        let endpoint = nominal.min(end);
        // Sample the final pose once even when the script ends between frames.
        let earlier = self.earlier_samples(nominal, endpoint, fps);
        self.blend_ending_at(earlier, endpoint, sums, capture)
    }

    fn earlier_samples(
        self,
        nominal: Duration,
        endpoint: Duration,
        fps: u32,
    ) -> impl Iterator<Item = Duration> {
        self.sample_offsets()
            .map(move |offset| {
                nominal.saturating_sub(Duration::from_secs_f64(-offset / f64::from(fps)))
            })
            .take_while(move |time| *time < endpoint)
    }
}

impl<S> PreviewScenario<S> {
    /// Record an owned-tree preview with the same timeline used by screenshots.
    pub fn record_tree_frames<V: plico_tree::TreeView>(
        self,
        fps: u32,
        create: impl FnOnce(S) -> V,
        emit: impl FnMut(Duration, CapturedFrame) -> Result<(), PreviewError>,
    ) -> Result<(), PreviewError> {
        self.record_source_frames_in(
            &mut CaptureSession::default(),
            fps,
            |state, clock| plico_tree::TreeSource::with_clock(create(state), clock),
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
        let (first_frame, last_frame, end) = self.recording_bounds(fps)?;
        let viewport = self.viewport;
        let options = viewport.capture_options();
        let capture_viewport = options
            .try_into()
            .map_err(|source| PreviewError::Capture { source })?;
        let clock = VirtualClock::default();
        let mut source = create(self.state, clock.clone());
        source.set_semantics_enabled(!self.steps.is_empty());
        let mut text = TextContext::new();
        let renderer = session
            .renderer()
            .map_err(|source| PreviewError::Capture { source })?;
        crate::capture::configure_text(renderer, &mut text, viewport.scale)
            .map_err(|source| PreviewError::Capture { source })?;
        if !self.steps.is_empty() {
            paint_timeline_state(&mut source, &mut text, viewport)?;
        }
        let mut steps = self.steps.into_iter().peekable();
        let mut step_time_ms = 0;
        let mut advance = |source: &mut F, text: &mut TextContext, time| {
            while let Some(step) = steps.peek() {
                let next = step_time_ms + step.after_ms;
                let action_time = Duration::from_millis(next);
                if action_time > time {
                    break;
                }
                clock.set(action_time).map_err(clock_error)?;
                let step = steps.next().unwrap();
                apply_step(source, text, viewport, &step.command)?;
                step_time_ms = next;
            }
            clock.set(time).map_err(clock_error)
        };
        let mut sums = Vec::new();
        for index in 0..=last_frame {
            let ns = index * 1_000_000_000 / u128::from(fps);
            let timestamp = Duration::new((ns / 1_000_000_000) as u64, (ns % 1_000_000_000) as u32);
            if index < first_frame {
                // Replay the same virtual samples as an uncropped recording.
                // Scene construction drives retained paint-time animations.
                let samples = self
                    .motion_blur
                    .earlier_samples(timestamp, timestamp, fps)
                    .chain(std::iter::once(timestamp));
                for time in samples {
                    advance(&mut source, &mut text, time)?;
                    crate::capture::prepare_with_text(&mut source, &mut text, capture_viewport)
                        .map_err(|source| PreviewError::Capture { source })?;
                }
                continue;
            }
            let image = self
                .motion_blur
                .expose(timestamp, end, fps, &mut sums, |time| {
                    advance(&mut source, &mut text, time)?;
                    session
                        .render_retained_with_text(&mut source, &mut text, capture_viewport)
                        .map_err(|source| PreviewError::Capture { source })
                })?;
            emit(timestamp.min(end), image)?;
        }
        Ok(())
    }

    fn recording_bounds(&self, fps: u32) -> Result<(u128, u128, Duration), PreviewError> {
        let end_ms = self
            .steps
            .iter()
            .try_fold(self.time_ms, |elapsed, step| {
                elapsed.checked_add(step.after_ms)
            })
            .ok_or_else(timeline_overflow)?;
        if self.record_from_ms > end_ms {
            return Err(PreviewError::RecordingStart {
                start_ms: self.record_from_ms,
                end_ms,
            });
        }
        let frame_at = |ms| (u128::from(ms) * u128::from(fps)).div_ceil(1000);
        Ok((
            frame_at(self.record_from_ms),
            frame_at(end_ms),
            Duration::from_millis(end_ms),
        ))
    }

    /// Encode an owned-tree preview with the installed FFmpeg.
    pub fn record_tree_mp4<V: plico_tree::TreeView>(
        self,
        output: impl AsRef<Path>,
        fps: u32,
        create: impl FnOnce(S) -> V,
    ) -> Result<(), PreviewError> {
        self.record_source_mp4(output, fps, |state, clock| {
            plico_tree::TreeSource::with_clock(create(state), clock)
        })
    }

    /// Encode any preview source. A failed script or encoder leaves the destination intact.
    pub fn record_source_mp4<F: PreviewSource>(
        self,
        output: impl AsRef<Path>,
        fps: u32,
        create: impl FnOnce(S, VirtualClock) -> F,
    ) -> Result<(), PreviewError> {
        use std::io::Write;
        use std::process::{Command as Process, Stdio};
        validate_fps(fps)?;
        self.motion_blur.validate()?;
        let (width, height) = self.physical_size()?;
        self.recording_bounds(fps)?;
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
        let result = self.record_source_frames_in(
            &mut CaptureSession::default(),
            fps,
            create,
            |_, frame| stdin.write_all(frame.rgba()).map_err(recording_io),
        );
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
