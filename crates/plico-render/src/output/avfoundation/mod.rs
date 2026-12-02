//! AVFoundation frame timings and codec settings follow MyGO plugins/render/sink_darwin.go (MIT).
mod sound;
mod writer;
use super::{Composition, Error, VideoOptions, frame_rate, frames_with_audio};
use crate::{Codec, Frame, audio::Track};
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_av_foundation::*;
use objc2_core_media::CMTime;
use objc2_foundation::{NSDictionary, NSString, NSURL};
use plico::UiContext;
use std::{ffi::CString, fmt::Display, os::unix::ffi::OsStrExt, path::Path};
use writer::Writer;

fn failed(reason: impl Display) -> Error {
    Error::SystemEncoder {
        message: format!("AVFoundation: {reason}"),
    }
}
fn unsupported(reason: impl Display) -> Error {
    Error::UnsupportedEncoder {
        message: format!("AVFoundation: {reason}"),
    }
}
fn url(path: &Path) -> Result<Retained<NSURL>, Error> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(failed)?;
    Ok(unsafe {
        NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(
            std::ptr::NonNull::new(path.as_ptr().cast_mut()).unwrap(),
            false,
            None,
        )
    })
}
fn dict(pairs: &[(&NSString, &AnyObject)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let (keys, values): (Vec<_>, Vec<_>) = pairs.iter().copied().unzip();
    NSDictionary::from_slices(&keys, &values)
}

fn wait_for_completion(
    rx: std::sync::mpsc::Receiver<()>,
    cancel: &crate::Cancellation,
) -> Result<(), Error> {
    use std::{sync::mpsc::RecvTimeoutError, time::Duration};
    loop {
        match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(()) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => cancel.check()?,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(failed("completion block was dropped"));
            }
        }
    }
}

struct Format {
    width: u32,
    height: u32,
    num: u64,
    den: u64,
    codec: Codec,
    mov: bool,
    alpha: bool,
    bitrate: u64,
}
impl Format {
    fn timestamp(&self, frame: u64) -> Result<CMTime, Error> {
        let ticks = i64::try_from(u128::from(frame) * u128::from(self.den))
            .map_err(|_| failed("frame time exceeds CMTime range"))?;
        Ok(unsafe { CMTime::new(ticks, self.num as i32) })
    }
    fn file_type(&self) -> &'static AVFileType {
        unsafe {
            if self.mov {
                AVFileTypeQuickTimeMovie
            } else {
                AVFileTypeMPEG4
            }
        }
        .expect("required AVFoundation file type")
    }
}

pub(super) fn encode<F>(
    comp: &mut Composition<F>,
    output: &Path,
    container: &str,
    codec: Codec,
    opts: VideoOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    if container == "webm" {
        return Err(unsupported("WebM requires Encoder::Ffmpeg"));
    }
    let (num, den) = frame_rate(comp.fps);
    let fmt = Format {
        width: comp.width,
        height: comp.height,
        num,
        den,
        codec,
        mov: container == "mov",
        alpha: comp.transparent && codec == Codec::ProRes4444,
        bitrate: opts.bitrate.filter(|b| *b > 0).unwrap_or_else(|| {
            let bpp = if codec == Codec::H264 { 0.2 } else { 0.12 };
            (f64::from(comp.width) * f64::from(comp.height) * num as f64 / den as f64 * bpp)
                .max(500000.) as u64
        }),
    };
    let first = opts.frames.from;
    let count = opts.frames.span(comp.frame_count)?.end - first;
    let end = fmt.timestamp(count)?;
    let temp = tempfile::tempdir_in(output.parent().unwrap_or(Path::new("."))).map_err(failed)?;
    let picture = temp.path().join(if fmt.mov {
        "picture.mov"
    } else {
        "picture.mp4"
    });
    let cancel = opts.frames.cancellation.clone();
    autoreleasepool(|_| {
        let mut writer = Writer::open(&fmt, &picture)?;
        let mut track = Track::new(num, den, first);
        let mut previous: Option<(u64, plico_desktop::CapturedFrame)> = None;
        frames_with_audio(comp, opts.frames, true, |index, image, plays| {
            track.write(temp.path(), index, plays)?;
            if !opts.constant_rate
                && previous.as_ref().is_some_and(|(_, last)| {
                    last.rgba().as_ptr() == image.rgba().as_ptr() || last.rgba() == image.rgba()
                })
            {
                return Ok(());
            }
            let at = index - first;
            autoreleasepool(|_| writer.frame(&fmt, at, &image, &cancel))?;
            if !opts.constant_rate {
                previous = Some((at, image));
            }
            Ok(())
        })?;
        if let Some((at, image)) = previous
            && at < count - 1
        {
            autoreleasepool(|_| writer.frame(&fmt, count - 1, &image, &cancel))?;
        }
        writer.finish(end, &cancel)?;
        drop(writer);
        let encoded = if let Some(pcm) = track.into_pcm() {
            let audio = temp.path().join("sound.m4a");
            sound::encode(
                &pcm,
                &audio,
                opts.audio_bitrate.filter(|b| *b > 0).unwrap_or(192000),
                &cancel,
            )?;
            let combined = temp.path().join(if fmt.mov {
                "combined.mov"
            } else {
                "combined.mp4"
            });
            sound::mux(&picture, &audio, &combined, &fmt, end, &cancel)?;
            combined
        } else {
            picture
        };
        cancel.check()?;
        std::fs::rename(encoded, output).map_err(failed)
    })
}
