use super::Error;
use super::writer::{add_audio, mf, sample, writer};
use std::{fs::File, io::Read, path::Path};
use windows::Win32::Media::MediaFoundation::*;

/// Copy the already compressed video samples into the final MP4 with the new AAC track.
pub(super) fn mux(video: &Path, pcm: &Path, output: &Path, bitrate: u64) -> Result<(), Error> {
    let io = |source| Error::Io {
        operation: "read soundtrack",
        path: pcm.into(),
        source,
    };
    let mut pcm_file = File::open(pcm).map_err(io)?;
    let frames = pcm_file.metadata().map_err(io)?.len() / 4;
    let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    let mut audio_at = 0;
    let mut bytes = [0u8; 4800 * 4];
    unsafe {
        let reader = super::native::source(video).map_err(|e| mf("open encoded video", e))?;
        let media = reader
            .GetNativeMediaType(v, 0)
            .map_err(|e| mf("read compressed stream format", e))?;
        reader
            .SetCurrentMediaType(v, None, &media)
            .map_err(|e| mf("select compressed video", e))?;
        let out = writer(output).map_err(|e| mf("create MP4 muxer", e))?;
        let stream = out
            .AddStream(&media)
            .map_err(|e| mf("add compressed video", e))?;
        out.SetInputMediaType(stream, &media, None)
            .map_err(|e| mf("enable compressed stream copy", e))?;
        let audio = add_audio(&out, bitrate).map_err(|e| mf("configure AAC", e))?;
        out.BeginWriting()
            .map_err(|e| mf("begin multiplexing", e))?;
        let mut write_audio = |until: u64| -> Result<(), Error> {
            let until = until.min(frames);
            while audio_at < until {
                let n = (until - audio_at).min(4800);
                let bytes = &mut bytes[..n as usize * 4];
                pcm_file.read_exact(bytes).map_err(io)?;
                let t = |i: u64| (u128::from(i) * 10_000_000 / 48_000) as i64;
                let s = sample(
                    bytes.len() as u32,
                    |out| out.copy_from_slice(bytes),
                    t(audio_at),
                    t(audio_at + n) - t(audio_at),
                )
                .map_err(|e| mf("create PCM sample", e))?;
                out.WriteSample(audio, &s)
                    .map_err(|e| mf("write AAC sample", e))?;
                audio_at += n;
            }
            Ok(())
        };
        loop {
            let (mut flags, mut ts, mut s) = (0, 0, None);
            reader
                .ReadSample(v, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut s))
                .map_err(|e| mf("read encoded video", e))?;
            if let Some(s) = s {
                write_audio((i128::from(ts.max(0)) * 48_000 / 10_000_000) as u64 + 24_000)?;
                out.WriteSample(stream, &s)
                    .map_err(|e| mf("copy encoded video", e))?;
            }
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(Error::SystemEncoder {
                    message: "Media Foundation source reader failed".into(),
                });
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        write_audio(frames)?;
        out.Finalize()
            .map_err(|e| mf("finalize multiplexed MP4", e))?;
    }
    Ok(())
}
