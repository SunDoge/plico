use super::*;
use std::io::Write;
use windows::Win32::Media::MediaFoundation::*;

fn encode_clip(dir: &Path, codec: Codec, audio: bool) -> Result<std::path::PathBuf, Error> {
    let path = dir.join("out.mp4");
    let (tx, rx) = sync_channel(16);
    let (ready, _started) = sync_channel(1);
    for i in 0..10 {
        let rgba = if i < 5 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        };
        tx.send(Input::Frame(
            i,
            CapturedFrame::from_premultiplied_rgba(320, 240, rgba.repeat(320 * 240)).unwrap(),
        ))
        .unwrap();
    }
    let pcm = audio.then(|| {
        let mut pcm = tempfile::NamedTempFile::new_in(dir).unwrap();
        let mut bytes = Vec::with_capacity(192000);
        for i in 0..48000 {
            let sample = if i < 9600 {
                0
            } else {
                ((i as f64 * std::f64::consts::TAU * 440.0 / 48000.0).sin() * 12000.0) as i16
            };
            bytes.extend_from_slice(&sample.to_le_bytes());
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        pcm.write_all(&bytes).unwrap();
        pcm.into_temp_path()
    });
    tx.send(Input::Finish(pcm)).unwrap();
    drop(tx);
    run(
        Format {
            width: 320,
            height: 240,
            num: 10,
            den: 1,
            codec,
            bitrate: 500000,
        },
        &path,
        192000,
        rx,
        ready,
    )?;
    Ok(path)
}

fn samples(reader: &IMFSourceReader, stream: u32) -> Vec<Vec<u8>> {
    let mut samples = Vec::new();
    unsafe {
        loop {
            let (mut flags, mut s) = (0, None);
            reader
                .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut s))
                .unwrap();
            assert_eq!(flags & MF_SOURCE_READERF_ERROR.0 as u32, 0);
            if let Some(s) = s {
                let buf = s.ConvertToContiguousBuffer().unwrap();
                let (mut data, mut len) = (std::ptr::null_mut(), 0);
                buf.Lock(&mut data, None, Some(&mut len)).unwrap();
                samples.push(std::slice::from_raw_parts(data, len as usize).to_vec());
                buf.Unlock().unwrap();
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
    }
    samples
}
#[test]
fn media_foundation_encodes_and_decodes_h264_with_optional_stereo_aac() {
    let _session = Session::start().unwrap();
    for with_audio in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = encode_clip(dir.path(), Codec::H264, with_audio).unwrap();
        unsafe {
            let reader = super::native::source(&path).unwrap();
            let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let a = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
            let ty = reader.GetNativeMediaType(v, 0).unwrap();
            assert_eq!(ty.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFVideoFormat_H264);
            assert_eq!(ty.GetUINT64(&MF_MT_FRAME_SIZE).unwrap(), (320 << 32) | 240);
            let decode = super::native::media().unwrap();
            decode
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .unwrap();
            decode.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap();
            reader.SetCurrentMediaType(v, None, &decode).unwrap();
            let frames = samples(&reader, v);
            assert_eq!(frames.len(), 10);
            for (i, frame) in frames.iter().enumerate() {
                let expected = if i < 5 { 63 } else { 32 };
                assert!(
                    frame[32].abs_diff(expected) < 8,
                    "frame {i} luma {}",
                    frame[32]
                );
            }
            if !with_audio {
                assert!(reader.GetNativeMediaType(a, 0).is_err());
                continue;
            }
            let reader = super::native::source(&path).unwrap();
            let ty = reader.GetNativeMediaType(a, 0).unwrap();
            assert_eq!(ty.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFAudioFormat_AAC);
            assert_eq!(ty.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap(), 2);
            assert_eq!(
                ty.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap(),
                48000
            );
            let decode = super::native::media().unwrap();
            decode
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .unwrap();
            decode.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).unwrap();
            decode.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).unwrap();
            reader.SetCurrentMediaType(a, None, &decode).unwrap();
            let waveform = samples(&reader, a).concat();
            let amplitude = |from: usize, to: usize| {
                waveform[from * 4..to * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
                    .max()
                    .unwrap()
            };
            assert!(amplitude(2400, 4800) < 100);
            assert!(amplitude(24000, 36000) > 8000);
        }
    }
}

#[test]
fn hevc_produces_the_requested_codec_or_reports_an_unavailable_encoder() {
    let dir = tempfile::tempdir().unwrap();
    let _session = Session::start().unwrap();
    match encode_clip(dir.path(), Codec::Hevc, false) {
        Ok(path) => unsafe {
            let reader = super::native::source(&path).unwrap();
            let ty = reader
                .GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0)
                .unwrap();
            assert_eq!(ty.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFVideoFormat_HEVC);
        },
        Err(Error::UnsupportedEncoder { message }) => {
            eprintln!("{message}");
            assert!(!dir.path().join("out.mp4").exists());
        }
        Err(e) => panic!("unexpected HEVC failure: {e}"),
    }
}
