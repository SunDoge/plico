//! FFmpeg video formats matched to MyGO plugins/render at 2b2ff53d.
use super::{Composition, Error, VideoOptions, frame_rate, frames_with_audio};
use crate::Frame;
use ffmpeg_sidecar::command::FfmpegCommand;
use plico::UiContext;
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Compression for video output. Auto selects VP9 for WebM and H.264 otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codec {
    #[default]
    Auto,
    H264,
    Hevc,
    /// Apple ProRes 422 HQ.
    ProRes,
    /// Apple ProRes 4444, preserving alpha for transparent compositions.
    ProRes4444,
    Vp9,
}

pub fn video<F>(
    comp: &mut Composition<F>,
    path: impl AsRef<Path>,
    options: VideoOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    let cancellation = options.frames.cancellation.clone();
    cancellation.check()?;
    comp.validate()?;
    options.frames.span(comp.frame_count)?;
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
        "mov" => "mov",
        _ => {
            return Err(Error::VideoFormat {
                message: "video output must end in .mp4, .m4v, .mov or .webm".into(),
            });
        }
    };
    let codec = match options.codec {
        Codec::Auto if container == "webm" => Codec::Vp9,
        Codec::Auto => Codec::H264,
        codec => codec,
    };
    let prores = matches!(codec, Codec::ProRes | Codec::ProRes4444);
    if (codec == Codec::Vp9) != (container == "webm") || prores && container != "mov" {
        return Err(Error::VideoFormat {
            message: format!("{codec:?} cannot be written in {container}"),
        });
    }
    if !prores && (!comp.width.is_multiple_of(2) || !comp.height.is_multiple_of(2)) {
        return Err(Error::InvalidComposition {
            message: format!("{codec:?} requires even dimensions"),
        });
    }
    let alpha = comp.transparent && matches!(codec, Codec::Vp9 | Codec::ProRes4444);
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
    if options.encoder == super::Encoder::System {
        #[cfg(all(target_os = "linux", feature = "linux-gstreamer"))]
        {
            let overwrite = options.overwrite;
            super::gstreamer::encode(comp, &temporary, container, codec, options)?;
            cancellation.check()?;
            return publish_video(temporary, path, overwrite);
        }
        #[cfg(target_os = "macos")]
        {
            let overwrite = options.overwrite;
            super::avfoundation::encode(comp, &temporary, container, codec, options)?;
            cancellation.check()?;
            return publish_video(temporary, path, overwrite);
        }
        #[cfg(windows)]
        {
            super::media_foundation::encode(
                comp,
                &temporary,
                container,
                codec,
                options.frames,
                options.bitrate,
                options.audio_bitrate,
            )?;
            cancellation.check()?;
            return publish_video(temporary, path, options.overwrite);
        }
        #[cfg(not(any(target_os="macos",windows,all(target_os="linux",feature="linux-gstreamer"))))]
        return Err(Error::UnsupportedEncoder {
            message: "system video encoding requires macOS, Windows or Linux with the linux-gstreamer feature; select Encoder::Ffmpeg for this build".into(),
        });
    }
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
    let bpp = if matches!(codec, Codec::Hevc | Codec::Vp9) {
        0.12
    } else {
        0.2
    };
    let bitrate = options.bitrate.filter(|rate| *rate > 0).unwrap_or_else(|| {
        let pixels_per_second =
            f64::from(comp.width) * f64::from(comp.height) * rate_num as f64 / rate_den as f64;
        ((pixels_per_second * bpp) as u64).max(500_000)
    });
    match codec {
        Codec::H264 | Codec::Hevc => {
            let encoder = if codec == Codec::H264 {
                "libx264"
            } else {
                "libx265"
            };
            command.args([
                "-c:v",
                encoder,
                "-preset",
                "medium",
                "-pix_fmt",
                "yuv420p",
                "-b:v",
                &bitrate.to_string(),
            ]);
            if codec == Codec::Hevc {
                command.args(["-tag:v", "hvc1"]);
            }
        }
        Codec::ProRes | Codec::ProRes4444 => {
            let (profile, format) = match (codec, alpha) {
                (Codec::ProRes, _) => ("3", "yuv422p10le"),
                (_, true) => ("4", "yuva444p10le"),
                _ => ("4", "yuv444p10le"),
            };
            command.args([
                "-c:v",
                "prores_ks",
                "-profile:v",
                profile,
                "-pix_fmt",
                format,
            ]);
        }
        Codec::Vp9 => {
            let format = if alpha { "yuva420p" } else { "yuv420p" };
            command.args([
                "-c:v",
                "libvpx-vp9",
                "-pix_fmt",
                format,
                "-row-mt",
                "1",
                "-b:v",
                &bitrate.to_string(),
            ]);
        }
        Codec::Auto => unreachable!("codec selected from extension"),
    }
    if container == "mp4" {
        command.args(["-movflags", "+faststart"]);
    }
    command.args(["-f", container]);
    command.overwrite().output(&temporary);
    let mut child = command.spawn().map_err(|source| Error::Io {
        operation: "start ffmpeg",
        path: PathBuf::from(&binary),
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

        let write = if alpha {
            stdin.write_all(&image.into_straight_rgba())
        } else {
            stdin.write_all(image.rgba())
        };
        write.map_err(|source| Error::Io {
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
    cancellation.check()?;
    let temporary = soundtrack.mux(&binary, temporary, container, options.audio_bitrate)?;
    cancellation.check()?;
    publish_video(temporary, path, options.overwrite)
}

fn publish_video(temporary: tempfile::TempPath, path: &Path, overwrite: bool) -> Result<(), Error> {
    let published = if overwrite {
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
