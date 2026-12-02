use super::{source::Source, *};

const STALLED: Duration = Duration::from_millis(100);

/// Paces a host decoder with presentation timestamps supplied by the caller.
/// Construct once, outside a view. Worker notifications should wake the host;
/// `advance` returns an absolute timestamp for its next timed repaint.
pub struct FramePlayer<T> {
    source: Source<T>,
    first: Timed<T>,
    current: Timed<T>,
    duration: Option<Duration>,
    position: Duration,
    last: Option<Duration>,
    due: Option<Duration>,
    seeking: Option<Duration>,
    rate: f64,
    paused: bool,
    ended: bool,
    looping: bool,
    reduced: bool,
    waiting: bool,
    closed: bool,
    error: Option<FramePlayerError>,
}

impl<T> FramePlayer<T> {
    /// Decode the first image immediately so the initial presentation is ready.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new<D: FrameDecoder<Image = T> + Send>(
        mut decoder: D,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, FramePlayerError>
    where
        T: Send + Sync + 'static,
    {
        let frame = decoder
            .next(&DecodeContext::default())
            .map_err(|source| FramePlayerError::Decode { source })?
            .ok_or(FramePlayerError::Empty)?;
        let first = Timed {
            frame: Arc::new(frame.normalized()),
            start: Duration::ZERO,
            wrapped: false,
        };
        let duration = decoder.duration();
        let worker = worker::Worker::spawn(
            {
                let start = first.end();
                move || Some((decoder, start))
            },
            wake,
        )?;
        Ok(Self::with_source(Source::Worker(worker), first, duration))
    }

    /// Construct and use a thread-affine decoder entirely on the decoding
    /// worker. Waits for the first frame (or initialization error) before
    /// returning. Later frames use the same bounded queue and host wake callback.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_decoder_factory<D: FrameDecoder<Image = T>>(
        make: impl FnOnce() -> DecodeResult<D> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, FramePlayerError>
    where
        T: Send + Sync + 'static,
    {
        let (ready, first) = std::sync::mpsc::sync_channel(1);
        let worker = worker::Worker::spawn(
            move || {
                let initialized = (|| {
                    let mut decoder =
                        make().map_err(|source| FramePlayerError::Decode { source })?;
                    let image = decoder
                        .next(&DecodeContext::default())
                        .map_err(|source| FramePlayerError::Decode { source })?
                        .ok_or(FramePlayerError::Empty)?;
                    let frame = Timed {
                        frame: Arc::new(image.normalized()),
                        start: Duration::ZERO,
                        wrapped: false,
                    };
                    Ok((decoder, frame))
                })();
                match initialized {
                    Ok((decoder, frame)) => {
                        let start = frame.end();
                        ready.send(Ok((frame, decoder.duration()))).ok()?;
                        Some((decoder, start))
                    }
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        None
                    }
                }
            },
            wake,
        )?;
        let (first, duration) = first.recv().map_err(|_| FramePlayerError::Worker {
            source: std::io::Error::other("decoder worker stopped during initialization"),
        })??;
        Ok(Self::with_source(Source::Worker(worker), first, duration))
    }

    /// Play a small, already decoded clip without threads or asynchronous work.
    pub fn from_frames(frames: Vec<VideoFrame<T>>) -> Result<Self, FramePlayerError> {
        let mut at = Duration::ZERO;
        let frames: Vec<_> = frames
            .into_iter()
            .map(|frame| {
                let timed = Timed {
                    frame: Arc::new(frame.normalized()),
                    start: at,
                    wrapped: false,
                };
                at = timed.end();
                timed
            })
            .collect();
        if frames.is_empty() {
            return Err(FramePlayerError::Empty);
        }
        Self::with_table(source::FrameTable::Ready(frames), at)
    }

    pub(crate) fn from_indexed(
        ends: Vec<Duration>,
        image: impl FnMut(usize) -> DecodeResult<T> + Send + Sync + 'static,
    ) -> Result<Self, FramePlayerError> {
        let duration = *ends.last().ok_or(FramePlayerError::Empty)?;
        Self::with_table(
            source::FrameTable::Indexed {
                ends,
                image: Box::new(image),
            },
            duration,
        )
    }

    fn with_table(
        mut frames: source::FrameTable<T>,
        duration: Duration,
    ) -> Result<Self, FramePlayerError> {
        let first = frames.get(0)?;
        Ok(Self::with_source(
            Source::Memory {
                frames,
                next: 1,
                looping: false,
            },
            first,
            Some(duration),
        ))
    }

    fn with_source(source: Source<T>, first: Timed<T>, duration: Option<Duration>) -> Self {
        Self {
            source,
            current: first.clone(),
            first,
            duration,
            position: Duration::ZERO,
            last: None,
            due: None,
            seeking: None,
            rate: 1.,
            paused: false,
            ended: false,
            looping: false,
            reduced: false,
            waiting: false,
            closed: false,
            error: None,
        }
    }

    pub fn image(&self) -> &T {
        if self.reduced {
            &self.first.frame.image
        } else {
            &self.current.frame.image
        }
    }
    pub fn duration(&self) -> Option<Duration> {
        self.duration
    }
    pub fn playing(&self) -> bool {
        !self.paused && !self.ended && !self.closed
    }
    pub fn ended(&self) -> bool {
        self.ended
    }
    pub fn error(&self) -> Option<&FramePlayerError> {
        self.error.as_ref()
    }
    /// A local decoder has not yet delivered a due frame or a requested seek.
    pub fn waiting_for_frame(&self) -> bool {
        self.waiting || self.seeking.is_some()
    }
    pub fn rate(&self) -> f64 {
        self.rate
    }
    pub fn looping(&self) -> bool {
        self.looping
    }

    pub fn set_loop(&mut self, looping: bool) {
        self.looping = looping;
        self.source.set_loop(looping);
    }

    pub fn set_rate(&mut self, rate: f64) {
        self.rate = if rate.is_finite() && rate > 0. {
            rate
        } else {
            1.
        };
    }

    pub fn play(&mut self) {
        if self.closed {
            return;
        }
        self.paused = false;
        if self.ended {
            self.current = self.first.clone();
            self.seek(Duration::ZERO);
        }
    }
    pub fn pause(&mut self) {
        self.paused = true;
        self.stop_clock();
    }

    /// Asynchronously show the requested time, including while paused. Until
    /// decoded, the previous image remains available. Newer requests win.
    pub fn seek(&mut self, target: Duration) {
        if self.closed {
            return;
        }
        self.stop_clock();
        self.ended = false;
        self.error = None;
        self.waiting = false;
        self.seeking = Some(target);
        self.source.seek(target);
        if matches!(self.source, Source::Memory { .. })
            && let Some(packet) = self.source.read()
        {
            self.apply_seek(packet, target);
        }
    }

    /// Cancel outstanding work without waiting on decoder I/O. Dropping the
    /// player does the same. Further updates leave the last image in place.
    pub fn close(&mut self) {
        self.closed = true;
        self.waiting = false;
        self.seeking = None;
        self.stop_clock();
        self.source.close();
    }

    fn stop_clock(&mut self) {
        self.last = None;
        self.due = None;
    }

    fn playhead(&self, now: Duration) -> Duration {
        let Some(last) = self.last else {
            return self.position;
        };
        let until = self
            .due
            .filter(|&due| now.saturating_sub(due) > STALLED)
            .unwrap_or(now);
        self.position
            .saturating_add(scaled(until.saturating_sub(last), self.rate))
    }

    /// Interpolate only within the frame that has actually reached the screen.
    pub fn position(&self, now: Duration) -> Duration {
        self.playhead(now)
            .clamp(self.current.start, self.current.end())
    }

    pub fn advance(
        &mut self,
        now: Duration,
        visible: bool,
        reduced_motion: bool,
    ) -> Option<Duration> {
        self.reduced = reduced_motion;
        if self.closed {
            return None;
        }
        let run = visible && !reduced_motion && self.playing();
        self.source.active(run);
        if let Some(target) = self.seeking {
            let packet = self.source.read()?;
            self.apply_seek(packet, target);
        }
        if !run || !self.playing() {
            self.stop_clock();
            return None;
        }
        self.position = self.playhead(now);
        self.last = Some(now);
        self.waiting = false;
        // Indexed clips can jump straight to the displayed frame, even if a
        // high playback rate crosses many complete loops in one host frame.
        if matches!(self.source, Source::Memory { .. }) && self.position >= self.current.end() {
            let duration = self.duration.expect("indexed clip duration");
            if self.looping && self.position >= duration {
                let ns = self.position.as_nanos() % duration.as_nanos();
                self.position =
                    Duration::new((ns / 1_000_000_000) as u64, (ns % 1_000_000_000) as u32);
            }
            self.source.seek(self.position);
            match self.source.read()? {
                Packet::Frame(frame) => self.current = frame,
                packet => {
                    self.consume_terminal(packet);
                    return None;
                }
            }
            if self.position >= duration {
                self.finish(None);
                return None;
            }
        }

        let mut consumed = 0;
        while self.position >= self.current.end() {
            if consumed == AHEAD {
                self.due = Some(now);
                return self.due;
            }
            match self.source.read() {
                Some(Packet::Frame(frame)) => {
                    consumed += 1;
                    if frame.wrapped {
                        if !self.looping {
                            self.finish(None);
                            return None;
                        }
                        self.position = self.position.saturating_sub(self.current.end());
                    }
                    self.current = frame;
                }
                Some(packet) => {
                    self.consume_terminal(packet);
                    return None;
                }
                None => {
                    self.waiting = true;
                    self.due = None;
                    // Preserve the time already played, but exclude decode stalls.
                    self.last = None;
                    return None;
                }
            }
        }
        self.due =
            Some(now.saturating_add(scaled(self.current.end() - self.position, 1. / self.rate)));
        self.due
    }

    fn apply_seek(&mut self, packet: Packet<T>, target: Duration) {
        self.seeking = None;
        if let Packet::Frame(frame) = packet {
            self.current = frame;
            self.position = target.clamp(self.current.start, self.current.end());
            if self.position >= self.current.end() && !self.looping {
                self.finish(None);
            }
        } else if matches!(packet, Packet::End) {
            self.finish(Some(FramePlayerError::Empty));
        } else {
            self.consume_terminal(packet);
        }
    }

    fn consume_terminal(&mut self, packet: Packet<T>) {
        match packet {
            Packet::Error(error) => self.finish(Some(error)),
            Packet::End => self.finish(None),
            Packet::Frame(_) => unreachable!(),
        }
    }

    fn finish(&mut self, error: Option<FramePlayerError>) {
        self.position = self.current.end();
        self.stop_clock();
        self.waiting = false;
        if self.looping && error.is_none() {
            self.current = self.first.clone();
            self.position = Duration::ZERO;
            self.seek(Duration::ZERO);
        } else {
            self.ended = true;
            self.error = error;
        }
    }
}

fn scaled(duration: Duration, factor: f64) -> Duration {
    if duration.is_zero() {
        return Duration::ZERO;
    }
    Duration::try_from_secs_f64(duration.as_secs_f64() * factor).unwrap_or(Duration::MAX)
}
