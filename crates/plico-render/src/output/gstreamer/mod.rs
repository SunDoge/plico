// Linux system encoder adapted from MyGO plugins/render/sink_linux.go at 2b2ff53d (MIT).
mod encoders;
mod held;
mod pipeline;
use super::{Composition, Error, VideoOptions, frame_rate, frames_with_audio};
use crate::{Codec, Frame, audio::Track};
use gst::prelude::*;
use gstreamer as gst;
use pipeline::{Pipeline, require};
use plico::UiContext;
use std::{fmt::Display, path::Path};

fn unsupported(reason: impl Display) -> Error {
    Error::UnsupportedEncoder {
        message: reason.to_string(),
    }
}
fn failed(reason: impl Display) -> Error {
    Error::SystemEncoder {
        message: reason.to_string(),
    }
}

pub(super) fn encode<F>(
    comp: &mut Composition<F>,
    output: &Path,
    container: &str,
    codec: Codec,
    options: VideoOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    let VideoOptions {
        frames,
        bitrate,
        audio_bitrate,
        constant_rate,
        ..
    } = options;
    gst::init().map_err(unsupported)?;
    if comp.transparent && codec == Codec::Vp9 {
        return Err(unsupported(
            "the GStreamer VP9 pipeline accepts only opaque frames; select FFmpeg for alpha",
        ));
    }
    let (w, h) = (comp.width, comp.height);
    let encoder = encoders::select(codec, w, h)?;
    let (mux, demux) = match container {
        "mp4" => ("mp4mux", "qtdemux"),
        "mov" => ("qtmux", "qtdemux"),
        "webm" => ("webmmux", "matroskademux"),
        _ => return Err(unsupported("unsupported GStreamer container")),
    };
    require(mux)?;
    let parser = match codec {
        Codec::Hevc => "h265parse",
        Codec::H264 => "h264parse",
        _ => "",
    };
    let parser = if parser.is_empty() {
        String::new()
    } else {
        require(parser)?;
        format!("{parser} ! ")
    };
    let mux_options = if container == "mp4" {
        "faststart=true"
    } else {
        ""
    };
    let (num, den) = frame_rate(comp.fps);
    let bitrate = bitrate.filter(|b| *b > 0).unwrap_or_else(|| {
        let bpp = if codec == Codec::H264 { 0.2 } else { 0.12 };
        (f64::from(w) * f64::from(h) * num as f64 / den as f64 * bpp).max(500_000.) as u64
    });
    let desc = format!(
        "appsrc name=video format=time ! videoconvert ! video/x-raw,format={},colorimetry=bt709 ! queue ! {} ! {parser}{mux} {mux_options} ! filesink name=out",
        encoder.format,
        encoder.description(bitrate, 2 * (num + den / 2) / den)
    );
    let dir = output.parent().unwrap_or(Path::new("."));
    let intermediate = tempfile::NamedTempFile::new_in(dir)
        .map_err(|source| Error::Io {
            operation: "reserve GStreamer video",
            path: dir.into(),
            source,
        })?
        .into_temp_path();
    let mut track = Track::new(num, den, frames.from);
    {
        let pipeline = Pipeline::new(&desc)?;
        pipeline.location("out", &intermediate)?;
        let source = pipeline
            .element("video")?
            .downcast::<gstreamer_app::AppSrc>()
            .map_err(|_| failed("invalid appsrc"))?;
        // RGBx keeps the already-premultiplied color over black. All supported system codecs are opaque.
        source.set_caps(Some(
            &gst::Caps::builder("video/x-raw")
                .field("format", "RGBx")
                .field("width", w as i32)
                .field("height", h as i32)
                .field("framerate", gst::Fraction::new(num as i32, den as i32))
                .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                .build(),
        ));
        let bound = 3 * u64::from(w) * u64::from(h) * 4;
        source.set_max_bytes(bound);
        let cancellation = frames.cancellation.clone();
        let first = frames.from;
        let timestamp = |i: u64| {
            gst::ClockTime::from_nseconds(
                (u128::from(i) * u128::from(den) * 1_000_000_000 / u128::from(num)) as u64,
            )
        };
        let mut held = held::HeldFrames::new(constant_rate);
        pipeline.start()?;
        let mut push = |mut buffer: gst::Buffer, at, to| {
            cancellation.check()?;
            // Keep memory bounded while surfacing downstream errors even when an encoder stops consuming.
            while source.current_level_bytes() >= bound {
                cancellation.check()?;
                if pipeline.next(Some(gst::ClockTime::from_mseconds(10)))? {
                    return Err(failed("video pipeline ended before the final frame"));
                }
            }
            if pipeline.next(Some(gst::ClockTime::ZERO))? {
                return Err(failed("video pipeline ended before the final frame"));
            }
            let b = buffer.make_mut();
            b.set_pts(timestamp(at));
            b.set_duration(timestamp(to) - timestamp(at));
            source.push_buffer(buffer).map_err(failed)?;
            Ok(())
        };
        frames_with_audio(comp, frames, true, |index, frame, plays| {
            track.write(dir, index, plays)?;
            held.frame(index - first, frame.into_rgba(), &mut push)
        })?;
        held.finish(&mut push)?;
        source.end_of_stream().map_err(failed)?;
        pipeline.finish()?;
    }
    if let Some(pcm) = track.into_pcm() {
        let audio = encoders::audio(container)?;
        for plugin in [demux, "rawaudioparse", "audioconvert"] {
            require(plugin)?;
        }
        let bitrate = audio_bitrate.filter(|b| *b > 0).unwrap_or(192_000);
        let desc = format!(
            "filesrc name=encoded ! {demux} name=d d.video_0 ! queue ! {parser}mux. filesrc name=pcm ! rawaudioparse format=pcm pcm-format=s16le sample-rate=48000 num-channels=2 ! audioconvert ! {audio} bitrate={bitrate} ! queue ! mux. {mux} {mux_options} name=mux ! filesink name=out"
        );
        let pipeline = Pipeline::new(&desc)?;
        pipeline.location("encoded", &intermediate)?;
        pipeline.location("pcm", &pcm)?;
        pipeline.location("out", output)?;
        pipeline.start()?;
        pipeline.finish()
    } else {
        intermediate.persist(output).map_err(|err| Error::Io {
            operation: "move encoded GStreamer video",
            path: output.into(),
            source: err.error,
        })?;
        Ok(())
    }
}
