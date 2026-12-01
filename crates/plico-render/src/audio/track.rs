use super::{Mixer, Play};
use crate::Error;
use std::{
    ffi::OsStr,
    io::{Seek, SeekFrom, Write},
    path::Path,
    process::Command,
};
use tempfile::{NamedTempFile, TempPath};

/// Spool stereo PCM lazily. The first declaration after silence seeks directly to its offset.
pub(crate) struct Track {
    mixer: Mixer,
    from: u64,
    file: Option<NamedTempFile>,
    bytes: Vec<u8>,
}

impl Track {
    pub fn new(num: u64, den: u64, from: u64) -> Self {
        Self {
            mixer: Mixer::new(num, den),
            from,
            file: None,
            bytes: Vec::new(),
        }
    }

    pub fn write(&mut self, dir: &Path, index: u64, plays: &[Play]) -> Result<(), Error> {
        let io = |source| Error::Io {
            operation: "write temporary soundtrack",
            path: dir.into(),
            source,
        };
        if self.file.is_none() {
            if plays.is_empty() {
                return Ok(());
            }
            let mut file = NamedTempFile::new_in(dir).map_err(io)?;
            let offset = (self.mixer.sample_at(index) - self.mixer.sample_at(self.from)) * 4;
            let offset = u64::try_from(offset)
                .map_err(|_| io(std::io::Error::other("soundtrack exceeds file size limit")))?;
            file.seek(SeekFrom::Start(offset)).map_err(io)?;
            self.file = Some(file);
        }
        let samples = self.mixer.frame(index, plays);
        self.bytes.clear();
        self.bytes.extend(
            samples
                .iter()
                .flat_map(|sample| ((sample * 32767.).round() as i16).to_le_bytes()),
        );
        self.file
            .as_mut()
            .unwrap()
            .write_all(&self.bytes)
            .map_err(io)
    }

    #[cfg(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", feature = "linux-gstreamer")
    ))]
    pub(crate) fn into_pcm(self) -> Option<TempPath> {
        self.file.map(NamedTempFile::into_temp_path)
    }

    pub fn mux(
        self,
        binary: &OsStr,
        video: TempPath,
        container: &str,
        bitrate: Option<u64>,
    ) -> Result<TempPath, Error> {
        let Some(audio) = self.file else {
            return Ok(video);
        };
        let audio = audio.into_temp_path();
        let dir = video.parent().unwrap_or(Path::new("."));
        let out = NamedTempFile::new_in(dir)
            .map_err(|source| Error::Io {
                operation: "reserve multiplexed video",
                path: dir.into(),
                source,
            })?
            .into_temp_path();
        let mut cmd = Command::new(binary);
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
            .arg(&video)
            .args(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"])
            .arg(&audio)
            .args([
                "-map",
                "0:v:0",
                "-map",
                "1:a:0",
                "-c:v",
                "copy",
                "-c:a",
                if container == "webm" {
                    "libopus"
                } else {
                    "aac"
                },
                "-b:a",
            ])
            .arg(bitrate.filter(|b| *b > 0).unwrap_or(192_000).to_string());
        if container == "mp4" {
            cmd.args(["-movflags", "+faststart"]);
        }
        let output = cmd
            .args(["-f", container])
            .arg(&out)
            .output()
            .map_err(|source| Error::Io {
                operation: "multiplex soundtrack",
                path: binary.into(),
                source,
            })?;
        if !output.status.success() {
            return Err(Error::Ffmpeg {
                message: String::from_utf8_lossy(&output.stderr).trim().into(),
            });
        }
        Ok(out)
    }
}
