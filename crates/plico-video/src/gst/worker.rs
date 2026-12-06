use super::{
    GstreamerFrame, GstreamerOptions, GstreamerSnapshot, GstreamerState, frame::RgbaFrames,
    input::Input,
};
#[cfg(feature = "gstreamer-wgpu")]
use super::{
    GstreamerNv12Frame,
    native_frames::{NativeFrame, NativeFrames},
};
use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSink, AppSinkCallbacks};
use std::{
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::Duration,
};

pub(super) enum Command {
    Play(bool),
    Seek(Duration),
    Loop(bool),
    Mute(bool),
    Sample,
    Preroll,
    MissingVideoDecoder(String),
    Message(gst::Message),
    Shutdown,
}

struct Playback {
    pipeline: gst::Pipeline,
    sink: AppSink,
    notified: Arc<AtomicBool>,
    requested_state: gst::State,
    prerolled: bool,
    preroll_sample: Option<gst::Sample>,
    missing_video_decoder: Option<String>,
    wants_playback: bool,
    looping: bool,
    live: bool,
    pending: bool,
    buffering: bool,
    ended: bool,
    seek: Option<Duration>,
    position: Duration,
    duration: Option<Duration>,
    seekable: bool,
    frames: RgbaFrames,
    frame: Option<GstreamerFrame>,
    #[cfg(feature = "gstreamer-wgpu")]
    native_frames: Option<NativeFrames>,
    #[cfg(feature = "gstreamer-wgpu")]
    nv12_frame: Option<GstreamerNv12Frame>,
    error: Option<String>,
}

pub(super) fn run(
    input: Input,
    options: GstreamerOptions,
    events: Sender<Command>,
    receiver: Receiver<Command>,
    snapshot: &Mutex<GstreamerSnapshot>,
    wake: &dyn Fn(),
) {
    let result = Playback::new(input, options, events)
        .and_then(|mut playback| playback.run(receiver, snapshot, wake));
    if let Err(error) = result {
        let mut snapshot = snapshot.lock().unwrap();
        snapshot.state = GstreamerState::Failed;
        snapshot.wants_playback = false;
        snapshot.error = Some(error);
        drop(snapshot);
        wake();
    }
}

impl Playback {
    fn new(
        input: Input,
        options: GstreamerOptions,
        events: Sender<Command>,
    ) -> Result<Self, String> {
        gst::init().map_err(|error| error.to_string())?;
        let pipeline = gst::ElementFactory::make("playbin")
            .build()
            .map_err(|error| error.to_string())?
            .downcast::<gst::Pipeline>()
            .map_err(|_| "playbin is not a GStreamer pipeline")?;
        let caps = gst::Caps::builder("video/x-raw");
        #[cfg(feature = "gstreamer-wgpu")]
        let prefer_native = options.prefer_nv12;
        #[cfg(not(feature = "gstreamer-wgpu"))]
        let prefer_native = false;
        let caps = if prefer_native {
            caps
        } else {
            caps.field("format", "RGBA")
        };
        let sink = AppSink::builder()
            .caps(&caps.build())
            .max_buffers(1)
            .drop(true)
            .wait_on_eos(false)
            .enable_last_sample(false)
            .sync(true)
            .build();
        let notified = Arc::new(AtomicBool::new(false));
        let sample_ready = {
            let events = events.clone();
            let notified = Arc::clone(&notified);
            move |_: &AppSink| {
                if !notified.swap(true, Ordering::AcqRel) {
                    let _ = events.send(Command::Sample);
                }
                Ok(gst::FlowSuccess::Ok)
            }
        };
        let preroll_events = events.clone();
        sink.set_callbacks(
            AppSinkCallbacks::builder()
                .new_preroll(move |_| {
                    let _ = preroll_events.send(Command::Preroll);
                    Ok(gst::FlowSuccess::Ok)
                })
                .new_sample(sample_ready)
                .build(),
        );
        pipeline.set_property("video-sink", &sink);
        if !options.audio_output {
            let audio = gst::ElementFactory::make("fakesink")
                .property("sync", true)
                .build()
                .map_err(|error| error.to_string())?;
            pipeline.set_property("audio-sink", &audio);
        }
        let progressive_download = input.install(&pipeline);
        pipeline.set_property("mute", options.muted);
        let flags = pipeline.property_value("flags");
        if let Some(class) = gst::glib::FlagsClass::with_type(flags.type_()) {
            // The current sink consumes CPU pixels. Use software decoders for
            // reproducible seeks, without changing the registry for other players.
            let mut flags = class
                .set_by_nick(flags, "force-sw-decoders")
                .unwrap_or_else(|flags| flags);
            if progressive_download {
                // A seekable download buffer lets demuxers read an index and
                // then a frame without overlapping push-mode HTTP seeks.
                flags = class
                    .set_by_nick(flags, "download")
                    .unwrap_or_else(|flags| flags);
                pipeline.set_property("ring-buffer-max-size", 32_u64 * 1024 * 1024);
            }
            pipeline.set_property_from_value("flags", &flags);
        }

        let bus = pipeline.bus().ok_or("playbin has no message bus")?;
        bus.set_sync_handler(move |_, message| {
            if matches!(
                message.view(),
                gst::MessageView::AsyncDone(_)
                    | gst::MessageView::Error(_)
                    | gst::MessageView::Eos(_)
                    | gst::MessageView::Buffering(_)
                    | gst::MessageView::DurationChanged(_)
            ) {
                let _ = events.send(Command::Message(message.clone()));
            } else if let Some(format) = missing_video_decoder(message) {
                let _ = events.send(Command::MissingVideoDecoder(format));
            }
            gst::BusSyncReply::Drop
        });

        let mut playback = Self {
            pipeline,
            sink,
            notified,
            requested_state: gst::State::Null,
            prerolled: false,
            preroll_sample: None,
            missing_video_decoder: None,
            wants_playback: options.autoplay,
            looping: options.looping,
            live: false,
            pending: false,
            buffering: false,
            ended: false,
            seek: None,
            position: Duration::ZERO,
            duration: None,
            seekable: false,
            frames: RgbaFrames::default(),
            frame: None,
            #[cfg(feature = "gstreamer-wgpu")]
            native_frames: prefer_native.then(NativeFrames::default),
            #[cfg(feature = "gstreamer-wgpu")]
            nv12_frame: None,
            error: None,
        };
        playback.set_state(gst::State::Paused)?;
        Ok(playback)
    }

    fn run(
        &mut self,
        receiver: Receiver<Command>,
        snapshot: &Mutex<GstreamerSnapshot>,
        wake: &dyn Fn(),
    ) -> Result<(), String> {
        loop {
            self.advance()?;
            self.publish(snapshot, wake);
            let command = if self.state() == GstreamerState::Playing {
                match receiver.recv_timeout(Duration::from_millis(100)) {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => {
                        self.refresh_position();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            } else {
                match receiver.recv() {
                    Ok(command) => command,
                    Err(_) => return Ok(()),
                }
            };
            match command {
                Command::Shutdown => return Ok(()),
                Command::Play(play) => {
                    self.wants_playback = play;
                    if play && self.ended {
                        self.request_seek(Duration::ZERO);
                    }
                }
                Command::Seek(position) => self.request_seek(position),
                Command::Loop(looping) => self.looping = looping,
                Command::Mute(muted) => self.pipeline.set_property("mute", muted),
                Command::Sample => {
                    self.notified.store(false, Ordering::Release);
                    self.take_sample(self.sink.try_pull_sample(gst::ClockTime::ZERO), false)?;
                }
                Command::Preroll => {
                    self.take_sample(self.sink.try_pull_preroll(gst::ClockTime::ZERO), true)?;
                }
                Command::MissingVideoDecoder(format) => self.missing_video_decoder = Some(format),
                Command::Message(message) => self.message(&message)?,
            }
        }
    }

    fn take_sample(&mut self, sample: Option<gst::Sample>, preroll: bool) -> Result<(), String> {
        if let Some(sample) = sample
            && self.seek.is_none()
        {
            if preroll {
                // The first playing sample can carry the already published preroll.
                self.preroll_sample = Some(sample.clone());
            } else if let Some(previous) = self.preroll_sample.take()
                && previous
                    .buffer()
                    .zip(sample.buffer())
                    .is_some_and(|(previous, current)| ptr::eq(previous, current))
                && previous.caps() == sample.caps()
                && previous.segment() == sample.segment()
            {
                return Ok(());
            }
            let timestamp = self.decode(&sample)?;
            if let Some(timestamp) = timestamp
                && !self.pending
                && !self.ended
            {
                self.position = timestamp;
            }
        }
        Ok(())
    }

    fn decode(&mut self, sample: &gst::Sample) -> Result<Option<Duration>, String> {
        #[cfg(feature = "gstreamer-wgpu")]
        if let Some(decoder) = &mut self.native_frames {
            return match decoder.decode(sample, &mut self.frames)? {
                NativeFrame::Rgba(frame) => {
                    let timestamp = frame.timestamp;
                    self.frame = Some(frame);
                    Ok(timestamp)
                }
                NativeFrame::Nv12(frame) => {
                    let timestamp = frame.timestamp;
                    self.nv12_frame = Some(frame);
                    Ok(timestamp)
                }
            };
        }
        let frame = self.frames.decode(sample)?;
        let timestamp = frame.timestamp;
        self.frame = Some(frame);
        Ok(timestamp)
    }

    fn message(&mut self, message: &gst::Message) -> Result<(), String> {
        match message.view() {
            gst::MessageView::AsyncDone(_) if message.src() == Some(self.pipeline.upcast_ref()) => {
                if !self.prerolled {
                    self.prerolled = true;
                    if self.pipeline.property::<i32>("n-video") == 0 {
                        return Err(self.missing_video_decoder.as_ref().map_or_else(
                            || "The media contains no playable video stream".into(),
                            |format| format!("GStreamer has no decoder for {format}"),
                        ));
                    }
                }
                self.pending = false;
                self.refresh_position();
                self.refresh_timeline();
            }
            gst::MessageView::DurationChanged(_) => self.refresh_timeline(),
            gst::MessageView::Buffering(buffering) if !self.live => {
                self.buffering = buffering.percent() < 100;
                if buffering.buffering_stats().0 == gst::BufferingMode::Download
                    && let Some(element) = message
                        .src()
                        .and_then(|source| source.downcast_ref::<gst::Element>())
                {
                    // Download threads can post percentages out of order.
                    let mut query = gst::query::Buffering::new(gst::Format::Percent);
                    if element.query(&mut query) {
                        self.buffering = query.percent().0;
                    }
                }
            }
            gst::MessageView::Eos(_) if self.seek.is_none() => {
                if self.looping && self.wants_playback {
                    self.request_seek(Duration::ZERO);
                } else {
                    self.ended = true;
                    self.wants_playback = false;
                    self.position = self.duration.unwrap_or(self.position);
                }
            }
            gst::MessageView::Error(error) => return Err(error.error().to_string()),
            _ => {}
        }
        Ok(())
    }

    fn advance(&mut self) -> Result<(), String> {
        if self.pending {
            return Ok(());
        }
        if self.seek.is_some() {
            self.set_state(gst::State::Paused)?;
            if self.pending {
                return Ok(());
            }
            let position = self.seek.take().unwrap();
            let nanos = position.as_nanos().min(i64::MAX as u128) as u64;
            match self.pipeline.seek_simple(
                gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
                gst::ClockTime::from_nseconds(nanos),
            ) {
                Ok(()) => {
                    self.pending = true;
                    self.preroll_sample = None;
                    self.error = None;
                    self.position = position;
                    return Ok(());
                }
                Err(error) => self.error = Some(format!("Could not seek: {error}")),
            }
        }
        let state = if self.wants_playback && !self.buffering && !self.ended {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        self.set_state(state)
    }

    fn request_seek(&mut self, position: Duration) {
        self.ended = false;
        self.seek = Some(
            self.duration
                .map_or(position, |duration| position.min(duration)),
        );
    }

    fn set_state(&mut self, state: gst::State) -> Result<(), String> {
        if self.requested_state != state {
            let transition = self
                .pipeline
                .set_state(state)
                .map_err(|error| format!("Could not change GStreamer playback state: {error}"))?;
            self.requested_state = state;
            if state == gst::State::Paused {
                self.frames.release_retired();
                #[cfg(feature = "gstreamer-wgpu")]
                if let Some(decoder) = &mut self.native_frames {
                    decoder.release_retired();
                }
            }
            self.pending = transition == gst::StateChangeSuccess::Async;
            self.live |= transition == gst::StateChangeSuccess::NoPreroll;
            if !self.pending {
                self.refresh_timeline();
            }
        }
        Ok(())
    }

    fn state(&self) -> GstreamerState {
        if self.ended {
            GstreamerState::Ended
        } else if self.buffering {
            GstreamerState::Buffering
        } else if self.requested_state == gst::State::Playing {
            GstreamerState::Playing
        } else if self.pending {
            GstreamerState::Loading
        } else {
            GstreamerState::Paused
        }
    }

    fn refresh_timeline(&mut self) {
        self.duration = self
            .pipeline
            .query_duration::<gst::ClockTime>()
            .map(|value| Duration::from_nanos(value.nseconds()));
        let mut query = gst::query::Seeking::new(gst::Format::Time);
        if self.pipeline.query(&mut query) {
            self.seekable = query.result().0;
        }
    }

    fn refresh_position(&mut self) {
        if self.seek.is_none()
            && let Some(position) = self.pipeline.query_position::<gst::ClockTime>()
        {
            self.position = Duration::from_nanos(position.nseconds());
        }
    }

    fn publish(&mut self, shared: &Mutex<GstreamerSnapshot>, wake: &dyn Fn()) {
        let mut snapshot = shared.lock().unwrap();
        let state = self.state();
        let new_frame = self.frame.is_some();
        #[cfg(feature = "gstreamer-wgpu")]
        let new_frame = new_frame || self.nv12_frame.is_some();
        let changed = new_frame
            || snapshot.state != state
            || snapshot.wants_playback != self.wants_playback
            || snapshot.position != self.position
            || snapshot.duration != self.duration
            || snapshot.seekable != self.seekable
            || snapshot.error != self.error;
        if changed {
            snapshot.state = state;
            snapshot.wants_playback = self.wants_playback;
            snapshot.position = self.position;
            snapshot.duration = self.duration;
            snapshot.seekable = self.seekable;
            snapshot.error.clone_from(&self.error);
            let retired = new_frame
                .then(|| std::mem::replace(&mut snapshot.frame, self.frame.take()))
                .flatten();
            #[cfg(feature = "gstreamer-wgpu")]
            let retired_nv12 = new_frame
                .then(|| std::mem::replace(&mut snapshot.nv12_frame, self.nv12_frame.take()))
                .flatten();
            drop(snapshot);
            if self.requested_state == gst::State::Playing {
                if let Some(frame) = retired {
                    self.frames.recycle(frame.image);
                }
                #[cfg(feature = "gstreamer-wgpu")]
                if let (Some(decoder), Some(frame)) = (&mut self.native_frames, retired_nv12) {
                    decoder.recycle(frame);
                }
            }
            wake();
        }
    }
}

// playbin can continue with audio when the decoder for a video track is missing.
fn missing_video_decoder(message: &gst::MessageRef) -> Option<String> {
    if message.type_() != gst::MessageType::Element {
        return None;
    }
    let structure = message.structure()?;
    if !structure.has_name("missing-plugin") || structure.get::<&str>("type").ok()? != "decoder" {
        return None;
    }
    let caps = structure.get::<gst::Caps>("detail").ok()?;
    let name = caps.structure(0)?.name().as_str();
    name.starts_with("video/").then(|| name.to_owned())
}

impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
