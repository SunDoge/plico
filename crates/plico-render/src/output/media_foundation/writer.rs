// Media types and stream setup follow MyGO plugins/render/sink_windows.go (MIT, 2b2ff53d).
use super::{Codec, Error};
use std::path::Path;
use windows::{
    Win32::{Media::MediaFoundation::*, System::Com::*},
    core::{GUID, Result as WinResult},
};

pub(super) fn mf(context: &str, e: windows::core::Error) -> Error {
    let message = format!("Media Foundation {context}: {e}");
    if e.code() == windows::Win32::Foundation::ERROR_MOD_NOT_FOUND.to_hresult()
        || e.code() == MF_E_TOPO_CODEC_NOT_FOUND
        || e.code() == windows::Win32::Foundation::REGDB_E_CLASSNOTREG
    {
        Error::UnsupportedEncoder { message }
    } else {
        Error::SystemEncoder { message }
    }
}
pub(super) struct Session;
impl Session {
    pub fn start() -> Result<Self, Error> {
        // All Media Foundation objects live on this dedicated MTA worker.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| mf("COM initialization", e))?;
            if let Err(e) = super::native::startup() {
                CoUninitialize();
                return Err(mf("startup", e));
            }
        }
        Ok(Self)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = super::native::shutdown();
            CoUninitialize();
        }
    }
}

pub(super) fn writer(path: &Path) -> WinResult<IMFSinkWriter> {
    unsafe {
        let attrs = super::native::attributes()?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        super::native::sink(path, &attrs)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Format {
    pub width: u32,
    pub height: u32,
    pub num: u64,
    pub den: u64,
    pub codec: Codec,
    pub bitrate: u32,
}
impl Format {
    pub fn stamp(self, index: u64) -> i64 {
        (u128::from(index) * u128::from(self.den) * 10_000_000 / u128::from(self.num)) as i64
    }
    fn media(self, sub: GUID) -> WinResult<IMFMediaType> {
        unsafe {
            let ty = super::native::media()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            ty.SetGUID(&MF_MT_SUBTYPE, &sub)?;
            ty.SetUINT64(
                &MF_MT_FRAME_SIZE,
                (u64::from(self.width) << 32) | u64::from(self.height),
            )?;
            ty.SetUINT64(&MF_MT_FRAME_RATE, (self.num << 32) | self.den)?;
            ty.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
            ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            ty.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            ty.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            ty.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            ty.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            Ok(ty)
        }
    }
    pub fn add(self, w: &IMFSinkWriter) -> WinResult<u32> {
        let (sub, profile) = if self.codec == Codec::Hevc {
            (MFVideoFormat_HEVC, 1)
        } else {
            (MFVideoFormat_H264, 100)
        };
        unsafe {
            let output = self.media(sub)?;
            output.SetUINT32(&MF_MT_MPEG2_PROFILE, profile)?;
            output.SetUINT32(&MF_MT_AVG_BITRATE, self.bitrate)?;
            let stream = w.AddStream(&output)?;
            let input = self.media(MFVideoFormat_NV12)?;
            input.SetUINT32(&MF_MT_DEFAULT_STRIDE, self.width)?;
            w.SetInputMediaType(stream, &input, None)?;
            Ok(stream)
        }
    }
}

pub(super) fn add_audio(w: &IMFSinkWriter, bitrate: u64) -> WinResult<u32> {
    unsafe {
        let media = |sub: &GUID| -> WinResult<IMFMediaType> {
            let t = super::native::media()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, sub)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            Ok(t)
        };
        let output = media(&MFAudioFormat_AAC)?;
        let bytes = [12_000, 16_000, 20_000, 24_000]
            .into_iter()
            .find(|b| u64::from(*b) * 8 >= bitrate)
            .unwrap_or(24_000);
        output.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
        let stream = w.AddStream(&output)?;
        let input = media(&MFAudioFormat_PCM)?;
        input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
        input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 192_000)?;
        w.SetInputMediaType(stream, &input, None)?;
        Ok(stream)
    }
}

pub(super) fn sample(
    len: u32,
    fill: impl FnOnce(&mut [u8]),
    time: i64,
    duration: i64,
) -> WinResult<IMFSample> {
    unsafe {
        let buffer = super::native::buffer(len)?;
        let mut ptr = std::ptr::null_mut();
        buffer.Lock(&mut ptr, None, None)?;
        // We own the new buffer exclusively until it is unlocked and attached to the sample.
        fill(std::slice::from_raw_parts_mut(ptr, len as usize));
        buffer.Unlock()?;
        buffer.SetCurrentLength(len)?;
        let s = super::native::sample()?;
        s.AddBuffer(&buffer)?;
        s.SetSampleTime(time)?;
        s.SetSampleDuration(duration)?;
        Ok(s)
    }
}
