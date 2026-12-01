//! Media Foundation MP4 sink. The video encoder and optional audio muxer share a private MTA.
mod mux;
mod native;
mod writer;
use super::{Composition, Error, FrameOptions, frame_rate, frames_with_audio, nv12};
use crate::{Codec, Frame, audio::Track};
use plico::UiContext;
use plico_desktop::CapturedFrame;
use std::{
    path::Path,
    sync::mpsc::{Receiver, SyncSender, sync_channel},
};
use tempfile::TempPath;
use writer::{Format, Session, mf, writer};

enum Input {
    Frame(u64, CapturedFrame),
    Finish(Option<TempPath>),
}

pub(super) fn encode<F>(
    comp: &mut Composition<F>,
    output: &Path,
    container: &str,
    codec: Codec,
    frames: FrameOptions,
    bitrate: Option<u64>,
    audio_bitrate: Option<u64>,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    if container != "mp4" || !matches!(codec, Codec::H264 | Codec::Hevc) {
        return Err(Error::UnsupportedEncoder{message:"Media Foundation supports H.264 and HEVC in MP4/M4V; select Encoder::Ffmpeg for other formats".into()});
    }
    let (num, den) = frame_rate(comp.fps);
    let bpp = if codec == Codec::H264 { 0.2 } else { 0.12 };
    let bitrate = bitrate.filter(|b| *b > 0).unwrap_or_else(|| {
        (f64::from(comp.width) * f64::from(comp.height) * num as f64 / den as f64 * bpp)
            .max(500_000.) as u64
    });
    let format = Format {
        width: comp.width,
        height: comp.height,
        num,
        den,
        codec,
        bitrate: bitrate.try_into().map_err(|_| Error::InvalidComposition {
            message: "video bitrate exceeds Media Foundation's 32-bit field".into(),
        })?,
    };
    let first = frames.from;
    let dir = output.parent().unwrap_or(Path::new("."));
    let mut track = Track::new(num, den, first);
    std::thread::scope(|scope| {
        let (tx, rx) = sync_channel(2);
        let (ready, started) = sync_channel(0);
        let worker = scope.spawn(move || {
            run(
                format,
                output,
                audio_bitrate.filter(|b| *b > 0).unwrap_or(192000),
                rx,
                ready,
            )
        });
        let result = if started.recv().is_ok() {
            frames_with_audio(comp, frames, true, |index, frame, plays| {
                track.write(dir, index, plays)?;
                tx.send(Input::Frame(index - first, frame))
                    .map_err(|_| stopped())
            })
            .and_then(|()| {
                tx.send(Input::Finish(track.into_pcm()))
                    .map_err(|_| stopped())
            })
        } else {
            Err(stopped())
        };
        drop(tx);
        worker.join().map_err(|_| stopped())??;
        result
    })
}
fn stopped() -> Error {
    Error::SystemEncoder {
        message: "Media Foundation worker stopped".into(),
    }
}

fn run(
    format: Format,
    output: &Path,
    audio_bitrate: u64,
    rx: Receiver<Input>,
    ready: SyncSender<()>,
) -> Result<(), Error> {
    let _session = Session::start()?;
    let dir = output.parent().unwrap_or(Path::new("."));
    let intermediate = tempfile::Builder::new()
        .suffix(".mp4")
        .tempfile_in(dir)
        .map_err(|source| Error::Io {
            operation: "reserve Media Foundation video",
            path: dir.into(),
            source,
        })?
        .into_temp_path();
    let w = writer(&intermediate).map_err(|e| mf("create MP4 writer", e))?;
    let vid = format
        .add(&w)
        .map_err(|e| mf("set video encoder input and output types", e))?;
    unsafe { w.BeginWriting() }.map_err(|e| mf("begin video encoding", e))?;
    if ready.send(()).is_err() {
        return Ok(());
    }
    for item in rx {
        match item {
            Input::Frame(i, frame) => {
                let len =
                    u32::try_from(u128::from(format.width) * u128::from(format.height) * 3 / 2)
                        .map_err(|_| Error::InvalidComposition {
                            message: "NV12 frame exceeds Media Foundation buffer limit".into(),
                        })?;
                let s = writer::sample(
                    len,
                    |dst| nv12::rgba_to_nv12(frame.rgba(), format.width as usize, dst),
                    format.stamp(i),
                    format.stamp(i + 1) - format.stamp(i),
                )
                .map_err(|e| mf("allocate NV12 sample", e))?;
                unsafe { w.WriteSample(vid, &s) }.map_err(|e| mf("write video", e))?;
            }
            Input::Finish(pcm) => {
                unsafe { w.Finalize() }.map_err(|e| mf("finalize video", e))?;
                drop(w);
                let completed = if let Some(pcm) = pcm {
                    let muxed = tempfile::Builder::new()
                        .suffix(".mp4")
                        .tempfile_in(dir)
                        .map_err(|source| Error::Io {
                            operation: "reserve Media Foundation mux output",
                            path: dir.into(),
                            source,
                        })?
                        .into_temp_path();
                    mux::mux(&intermediate, &pcm, &muxed, audio_bitrate)?;
                    muxed
                } else {
                    intermediate
                };
                completed.persist(output).map_err(|e| Error::Io {
                    operation: "move Media Foundation video",
                    path: output.into(),
                    source: e.error,
                })?;
                return Ok(());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
