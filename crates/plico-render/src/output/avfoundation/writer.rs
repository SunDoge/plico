use super::*;
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_video::*;
use objc2_foundation::NSNumber;
use std::{ptr::NonNull, time::Duration};

pub(super) struct Writer {
    writer: Retained<AVAssetWriter>,
    input: Retained<AVAssetWriterInput>,
    adaptor: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    alpha: Option<(&'static CFString, &'static CFString)>,
}
fn pixel_mode() -> Option<(&'static CFString, &'static CFString)> {
    // These globals were added in macOS 12. Older systems can still encode opaque video.
    let lib = libloading::os::unix::Library::this();
    unsafe {
        let key = lib
            .get::<*const &'static CFString>(b"kCVImageBufferAlphaChannelModeKey\0")
            .ok()?;
        let value = lib
            .get::<*const &'static CFString>(b"kCVImageBufferAlphaChannelMode_PremultipliedAlpha\0")
            .ok()?;
        Some((**key, **value))
    }
}
impl Writer {
    pub(super) fn open(f: &Format, path: &Path) -> Result<Self, Error> {
        unsafe {
            let alpha = if f.alpha {
                Some(pixel_mode().ok_or_else(|| {
                    unsupported("premultiplied ProRes alpha metadata requires macOS 12")
                })?)
            } else {
                None
            };
            let codec = match f.codec {
                Codec::H264 => AVVideoCodecTypeH264,
                Codec::Hevc => AVVideoCodecTypeHEVC,
                Codec::ProRes => AVVideoCodecTypeAppleProRes422HQ,
                Codec::ProRes4444 => AVVideoCodecTypeAppleProRes4444,
                _ => None,
            }
            .ok_or_else(|| unsupported("unavailable AVFoundation codec"))?;
            let writer =
                AVAssetWriter::assetWriterWithURL_fileType_error(&*url(path)?, f.file_type())
                    .map_err(failed)?;
            let timescale = (f.num * 600_u64.div_ceil(f.num)) as i32;
            writer.setMovieTimeScale(timescale);
            writer.setShouldOptimizeForNetworkUse(!f.mov);
            let width = NSNumber::numberWithUnsignedInt(f.width);
            let height = NSNumber::numberWithUnsignedInt(f.height);
            let colors = dict(&[
                (
                    AVVideoColorPrimariesKey.unwrap(),
                    AVVideoColorPrimaries_ITU_R_709_2.unwrap(),
                ),
                (
                    AVVideoTransferFunctionKey.unwrap(),
                    AVVideoTransferFunction_ITU_R_709_2.unwrap(),
                ),
                (
                    AVVideoYCbCrMatrixKey.unwrap(),
                    AVVideoYCbCrMatrix_ITU_R_709_2.unwrap(),
                ),
            ]);
            let mut settings: Vec<(&NSString, &AnyObject)> = vec![
                (AVVideoCodecKey.unwrap(), codec),
                (AVVideoWidthKey.unwrap(), &width),
                (AVVideoHeightKey.unwrap(), &height),
                (AVVideoColorPropertiesKey.unwrap(), &colors),
            ];
            let compression;
            if matches!(f.codec, Codec::H264 | Codec::Hevc) {
                let rate = ((f.num + f.den / 2) / f.den).max(1);
                let fps = NSNumber::numberWithUnsignedLongLong(rate);
                let gop = NSNumber::numberWithUnsignedLongLong(rate * 2);
                let bitrate = NSNumber::numberWithUnsignedLongLong(f.bitrate);
                let mut pairs: Vec<(&NSString, &AnyObject)> = vec![
                    (AVVideoAverageBitRateKey.unwrap(), &bitrate),
                    (AVVideoExpectedSourceFrameRateKey.unwrap(), &fps),
                    (AVVideoMaxKeyFrameIntervalKey.unwrap(), &gop),
                ];
                if f.codec == Codec::H264 {
                    pairs.push((
                        AVVideoProfileLevelKey.unwrap(),
                        AVVideoProfileLevelH264HighAutoLevel.unwrap(),
                    ));
                }
                compression = dict(&pairs);
                settings.push((AVVideoCompressionPropertiesKey.unwrap(), &compression));
            }
            let settings = dict(&settings);
            let vid = AVMediaTypeVideo.unwrap();
            if !writer.canApplyOutputSettings_forMediaType(Some(&settings), vid) {
                return Err(unsupported(format!(
                    "cannot apply {:?} video settings",
                    f.codec
                )));
            }
            let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(
                vid,
                Some(&settings),
            );
            if !writer.canAddInput(&input) {
                return Err(unsupported("cannot add video track"));
            }
            input.setMediaTimeScale(timescale);
            writer.addInput(&input);
            let surface = NSDictionary::<NSString, AnyObject>::new();
            let attrs = dict(&[
                (kCVPixelBufferIOSurfacePropertiesKey.as_ref(), &surface),
                (
                    kCVPixelBufferPixelFormatTypeKey.as_ref(),
                    &NSNumber::numberWithUnsignedInt(kCVPixelFormatType_32BGRA),
                ),
                (kCVPixelBufferWidthKey.as_ref(), &width),
                (kCVPixelBufferHeightKey.as_ref(), &height),
            ]);
            let adaptor=AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(&input,Some(&attrs));
            if !writer.startWriting() {
                return Err(failed(format!("start {:?}: {:?}", f.codec, writer.error())));
            }
            writer.startSessionAtSourceTime(f.timestamp(0)?);
            Ok(Self {
                writer,
                input,
                adaptor,
                alpha,
            })
        }
    }
    pub(super) fn frame(
        &mut self,
        f: &Format,
        index: u64,
        image: &plico_desktop::CapturedFrame,
        cancel: &crate::Cancellation,
    ) -> Result<(), Error> {
        unsafe {
            while !self.input.isReadyForMoreMediaData() {
                cancel.check()?;
                if self.writer.status() != AVAssetWriterStatus::Writing {
                    return Err(failed(format!("writer stopped: {:?}", self.writer.error())));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let pool = self
                .adaptor
                .pixelBufferPool()
                .ok_or_else(|| failed("no pixel buffer pool"))?;
            let mut raw = std::ptr::null_mut();
            let status =
                CVPixelBufferPool::create_pixel_buffer(None, &pool, NonNull::from(&mut raw));
            if status != 0 {
                return Err(failed(format!("allocate pixel buffer: {status}")));
            }
            let buffer =
                CFRetained::from_raw(NonNull::new(raw).ok_or_else(|| failed("null pixel buffer"))?);
            if let Some((key, value)) = self.alpha {
                buffer.set_attachment(key, value, CVAttachmentMode::ShouldPropagate);
            }
            if CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) != 0 {
                return Err(failed("lock pixel buffer"));
            }
            let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
            let stride = CVPixelBufferGetBytesPerRow(&buffer);
            let row = f.width as usize * 4;
            if base.is_null() || stride < row {
                CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty());
                return Err(failed("unexpected CVPixelBuffer layout"));
            }
            for (y, src) in image.rgba().chunks_exact(row).enumerate() {
                let dst = std::slice::from_raw_parts_mut(base.add(y * stride), row);
                for (dst, src) in dst
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(src.as_chunks::<4>().0)
                {
                    *dst = [src[2], src[1], src[0], if f.alpha { src[3] } else { 255 }];
                }
            }
            if CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) != 0 {
                return Err(failed("unlock pixel buffer"));
            }
            if !self
                .adaptor
                .appendPixelBuffer_withPresentationTime(&buffer, f.timestamp(index)?)
            {
                return Err(failed(format!(
                    "append pixel buffer: {:?}",
                    self.writer.error()
                )));
            }
            Ok(())
        }
    }
    pub(super) fn finish(
        &mut self,
        end: CMTime,
        cancel: &crate::Cancellation,
    ) -> Result<(), Error> {
        unsafe {
            self.input.markAsFinished();
            self.writer.endSessionAtSourceTime(end);
            let (tx, rx) = std::sync::mpsc::channel();
            self.writer
                .finishWritingWithCompletionHandler(&block2::RcBlock::new(move || {
                    let _ = tx.send(());
                }));
            wait_for_completion(rx, cancel)?;
            if self.writer.status() != AVAssetWriterStatus::Completed {
                return Err(failed(format!("finish video: {:?}", self.writer.error())));
            }
            Ok(())
        }
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        unsafe {
            if self.writer.status() == AVAssetWriterStatus::Writing {
                self.writer.cancelWriting();
            }
        }
    }
}
