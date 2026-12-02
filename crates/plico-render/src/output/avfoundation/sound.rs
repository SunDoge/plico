//! Late-bound soundtrack: encode the existing mixer spool to AAC, then
//! pass through both native tracks without a second video encode.
use super::*;
use objc2::AnyThread;
use objc2_avf_audio::*;
use objc2_core_media::CMTimeRange;
use objc2_foundation::NSNumber;
use std::{fs::File, io::Read};

pub(super) fn encode(
    pcm: &Path,
    path: &Path,
    bitrate: u64,
    cancel: &crate::Cancellation,
) -> Result<(), Error> {
    const FRAMES: u32 = 4096;
    let mut file = File::open(pcm).map_err(failed)?;
    let size = file.metadata().map_err(failed)?.len();
    if size % 4 != 0 {
        return Err(failed("misaligned stereo PCM spool"));
    }
    let mut left = size / 4;
    unsafe {
        let settings = dict(&[
            (
                AVFormatIDKey.unwrap(),
                &NSNumber::numberWithUnsignedInt(u32::from_be_bytes(*b"aac ")),
            ),
            (AVNumberOfChannelsKey.unwrap(), &NSNumber::numberWithInt(2)),
            (AVSampleRateKey.unwrap(), &NSNumber::numberWithInt(48000)),
            (
                AVEncoderBitRateKey.unwrap(),
                &NSNumber::numberWithUnsignedLongLong(bitrate),
            ),
        ]);
        let audio = AVAudioFile::initForWriting_settings_commonFormat_interleaved_error(
            AVAudioFile::alloc(),
            &*url(path)?,
            &settings,
            AVAudioCommonFormat::PCMFormatInt16,
            true,
        )
        .map_err(failed)?;
        let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
            AVAudioPCMBuffer::alloc(),
            &audio.processingFormat(),
            FRAMES,
        )
        .ok_or_else(|| failed("allocate AAC conversion buffer"))?;
        while left > 0 {
            cancel.check()?;
            let n = left.min(u64::from(FRAMES)) as u32;
            buffer.setFrameLength(n);
            let channels = buffer
                .int16ChannelData()
                .as_ref()
                .ok_or_else(|| failed("expected interleaved signed 16-bit PCM buffer"))?;
            let dst =
                std::slice::from_raw_parts_mut(channels.as_ptr().cast::<u8>(), n as usize * 4);
            file.read_exact(dst).map_err(failed)?;
            audio.writeFromBuffer_error(&buffer).map_err(failed)?;
            left -= u64::from(n);
        }
    }
    Ok(())
}

#[allow(deprecated)] // Synchronous local-file metadata APIs are available on macOS 11.
pub(super) fn mux(
    picture: &Path,
    audio: &Path,
    output: &Path,
    fmt: &Format,
    end: CMTime,
    cancel: &crate::Cancellation,
) -> Result<(), Error> {
    unsafe {
        let composition = AVMutableComposition::composition();
        let zero = fmt.timestamp(0)?;
        for (path, kind) in [
            (picture, AVMediaTypeVideo.unwrap()),
            (audio, AVMediaTypeAudio.unwrap()),
        ] {
            let asset = AVURLAsset::assetWithURL(&*url(path)?);
            let track = asset
                .tracksWithMediaType(kind)
                .firstObject()
                .ok_or_else(|| failed("missing intermediate track"))?;
            let target = composition
                .addMutableTrackWithMediaType_preferredTrackID(kind, 0)
                .ok_or_else(|| failed("cannot add passthrough track"))?;
            target.setNaturalTimeScale(track.naturalTimeScale());
            let range = CMTimeRange {
                start: zero,
                duration: CMTime::minimum(end, asset.duration()),
            };
            target
                .insertTimeRange_ofTrack_atTime_error(range, &track, zero)
                .map_err(failed)?;
        }
        let export = AVAssetExportSession::exportSessionWithAsset_presetName(
            &composition,
            AVAssetExportPresetPassthrough,
        )
        .ok_or_else(|| failed("no passthrough export session"))?;
        export.setOutputFileType(Some(fmt.file_type()));
        export.setOutputURL(Some(&*url(output)?));
        export.setShouldOptimizeForNetworkUse(!fmt.mov);
        let (tx, rx) = std::sync::mpsc::channel();
        export.exportAsynchronouslyWithCompletionHandler(&block2::RcBlock::new(move || {
            let _ = tx.send(());
        }));
        if let Err(err) = wait_for_completion(rx, cancel) {
            export.cancelExport();
            return Err(err);
        }
        if export.status() != AVAssetExportSessionStatus::Completed {
            return Err(failed(format!("mux audio and video: {:?}", export.error())));
        }
    }
    Ok(())
}
