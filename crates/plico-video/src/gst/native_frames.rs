use super::{
    GstreamerFrame,
    frame::{PlaneRows, RgbaFrames, plane_rows, stream_timestamp},
};
use gstreamer as gst;
use gstreamer_video::{
    VideoChromaSite, VideoColorMatrix, VideoColorRange, VideoConverter, VideoFormat, VideoFrame,
    VideoFrameRef, VideoInfo, VideoInterlaceMode, VideoTransferFunction, prelude::*,
};
use plico_wgpu::{ChromaSiting, YuvMatrix};
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
    time::Duration,
};

type MappedFrame = VideoFrame<gstreamer_video::video_frame::Readable>;
const MAX_MAPPED_FRAMES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Colorimetry {
    pub matrix: YuvMatrix,
    pub full_range: bool,
    pub siting: ChromaSiting,
}

impl Colorimetry {
    fn from_info(info: &VideoInfo) -> Option<Self> {
        if !matches!(info.format(), VideoFormat::Nv12 | VideoFormat::I420)
            || info.interlace_mode() != VideoInterlaceMode::Progressive
        {
            return None;
        }
        let color = info.colorimetry();
        if !matches!(
            color.transfer(),
            VideoTransferFunction::Unknown
                | VideoTransferFunction::Bt709
                | VideoTransferFunction::Bt601
                | VideoTransferFunction::Srgb
                | VideoTransferFunction::Gamma22
                | VideoTransferFunction::Gamma28
        ) {
            return None;
        }
        let matrix = match color.matrix() {
            VideoColorMatrix::Bt601 => YuvMatrix::Bt601,
            VideoColorMatrix::Bt709 => YuvMatrix::Bt709,
            VideoColorMatrix::Bt2020 => YuvMatrix::Bt2020,
            VideoColorMatrix::Unknown if info.height() < 720 => YuvMatrix::Bt601,
            VideoColorMatrix::Unknown => YuvMatrix::Bt709,
            _ => return None,
        };
        let siting = match info.chroma_site() {
            site if site.is_empty() => ChromaSiting::Centered,
            VideoChromaSite::JPEG => ChromaSiting::Centered,
            VideoChromaSite::MPEG2 => ChromaSiting::Left,
            VideoChromaSite::COSITED => ChromaSiting::TopLeft,
            _ => return None,
        };
        Some(Self {
            matrix,
            siting,
            full_range: color.range() == VideoColorRange::Range0_255,
        })
    }
}

/// CPU-resident two-plane picture delivered by the desktop decoder.
#[derive(Clone, Debug)]
pub struct GstreamerNv12Frame {
    pub(super) pixels: Arc<Planes>,
    pub(super) color: Colorimetry,
    pub timestamp: Option<Duration>,
}

pub(super) struct Planes {
    size: [u32; 2],
    mapped: Option<MappedFrame>,
    luma: Plane,
    chroma: Plane,
}

enum Plane {
    Decoder(usize),
    Packed(Vec<u8>),
}

impl Plane {
    fn packed(rows: PlaneRows<'_>, mut storage: Vec<u8>, share: bool) -> Self {
        if share && let Some(len) = rows.packed_len() {
            return Self::Decoder(len);
        }
        storage.clear();
        rows.copy_to(&mut storage);
        Self::Packed(storage)
    }

    fn bytes<'a>(&'a self, mapped: Option<&'a MappedFrame>, index: u32) -> &'a [u8] {
        match self {
            Self::Decoder(len) => &mapped
                .expect("mapped video plane")
                .plane_data(index)
                .expect("validated video plane")[..*len],
            Self::Packed(bytes) => bytes,
        }
    }

    fn into_storage(self) -> Vec<u8> {
        match self {
            Self::Decoder(_) => Vec::new(),
            Self::Packed(bytes) => bytes,
        }
    }
}

#[derive(Default)]
struct PackedPlanes {
    size: [u32; 2],
    luma: Vec<u8>,
    chroma: Vec<u8>,
}

impl std::fmt::Debug for Planes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Planes")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl GstreamerNv12Frame {
    pub fn dimensions(&self) -> [u32; 2] {
        self.pixels.size
    }

    /// Tightly packed luma bytes and interleaved CbCr bytes.
    pub fn planes(&self) -> (&[u8], &[u8]) {
        let mapped = self.pixels.mapped.as_ref();
        (
            self.pixels.luma.bytes(mapped, 0),
            self.pixels.chroma.bytes(mapped, 1),
        )
    }
}

pub(super) enum NativeFrame {
    Rgba(GstreamerFrame),
    Nv12(GstreamerNv12Frame),
}

enum Output {
    Rgba,
    Convert {
        converter: VideoConverter,
        info: VideoInfo,
        scratch: gst::Buffer,
    },
    Nv12(Colorimetry),
}

impl Output {
    fn for_input(info: &VideoInfo) -> Result<Self, String> {
        if let Some(color) = Colorimetry::from_info(info) {
            return Ok(Self::Nv12(color));
        }
        if info.format() == VideoFormat::Rgba {
            return Ok(Self::Rgba);
        }
        let output = VideoInfo::builder(VideoFormat::Rgba, info.width(), info.height())
            .fps(info.fps())
            .par(info.par())
            .interlace_mode(info.interlace_mode())
            .build()
            .map_err(|error| error.to_string())?;
        let converter =
            VideoConverter::new(info, &output, None).map_err(|error| error.to_string())?;
        let scratch = gst::Buffer::with_size(output.size()).map_err(|error| error.to_string())?;
        Ok(Self::Convert {
            converter,
            info: output,
            scratch,
        })
    }
}

#[derive(Default)]
pub(super) struct NativeFrames {
    input: Option<(gst::Caps, VideoInfo, Output)>,
    retired: VecDeque<PackedPlanes>,
    mapped: Vec<Weak<Planes>>,
}

impl NativeFrames {
    pub fn decode(
        &mut self,
        sample: &gst::Sample,
        rgba: &mut RgbaFrames,
    ) -> Result<NativeFrame, String> {
        let caps = sample.caps().ok_or("video frame has no caps")?;
        if self
            .input
            .as_ref()
            .is_none_or(|(previous, _, _)| previous.as_ref() != caps)
        {
            let info = VideoInfo::from_caps(caps).map_err(|error| error.to_string())?;
            let output = Output::for_input(&info)?;
            self.input = Some((caps.to_owned(), info, output));
            self.retired.clear();
        }
        let (_, info, output) = self.input.as_mut().expect("validated video caps");
        let buffer = sample.buffer().ok_or("video frame has no buffer")?;
        let timestamp = stream_timestamp(sample, buffer);
        if let Output::Nv12(color) = output {
            let frame = MappedFrame::from_buffer_readable(buffer.to_owned(), info)
                .map_err(|_| "could not map decoded video frame")?;
            // Readers can retain snapshots. Keep the decoder pool independent of
            // the number of pictures held by a slow consumer.
            self.mapped.retain(|frame| frame.strong_count() != 0);
            let share = self.mapped.len() < MAX_MAPPED_FRAMES;
            let pixels = Arc::new(prepare_nv12(frame, &mut self.retired, share)?);
            if pixels.mapped.is_some() {
                self.mapped.push(Arc::downgrade(&pixels));
            }
            return Ok(NativeFrame::Nv12(GstreamerNv12Frame {
                pixels,
                color: *color,
                timestamp,
            }));
        }
        let frame = VideoFrameRef::from_buffer_ref_readable(buffer, info)
            .map_err(|error| error.to_string())?;
        let image = match output {
            Output::Nv12(_) => unreachable!("handled native planes"),
            Output::Rgba => rgba.bitmap(&frame)?,
            Output::Convert {
                converter,
                info,
                scratch,
            } => {
                let mut output = VideoFrameRef::from_buffer_ref_writable(
                    scratch.get_mut().expect("private conversion buffer"),
                    info,
                )
                .map_err(|error| error.to_string())?;
                converter.frame_ref(&frame, &mut output);
                rgba.bitmap(&output)?
            }
        };
        Ok(NativeFrame::Rgba(GstreamerFrame { image, timestamp }))
    }

    pub fn recycle(&mut self, frame: GstreamerNv12Frame) {
        let Ok(pixels) = Arc::try_unwrap(frame.pixels) else {
            return;
        };
        let luma = pixels.luma.into_storage();
        let chroma = pixels.chroma.into_storage();
        if luma.capacity() == 0 && chroma.capacity() == 0 {
            return;
        }
        if self.retired.len() == 2 {
            self.retired.pop_front();
        }
        self.retired.push_back(PackedPlanes {
            size: pixels.size,
            luma,
            chroma,
        });
    }

    pub fn release_retired(&mut self) {
        self.retired.clear();
    }
}

fn prepare_nv12(
    mapped: MappedFrame,
    retired: &mut VecDeque<PackedPlanes>,
    share: bool,
) -> Result<Planes, String> {
    let frame = mapped.as_video_frame_ref();
    let size = [frame.width(), frame.height()];
    let [width, height] = size.map(|n| n as usize);
    let [cw, ch] = size.map(|n| n.div_ceil(2) as usize);
    let storage = retired
        .iter()
        .position(|planes| planes.size == size)
        .and_then(|index| retired.remove(index))
        .unwrap_or_default();
    let luma = Plane::packed(plane_rows(&frame, 0, width, height)?, storage.luma, share);
    let chroma = if frame.format() == VideoFormat::Nv12 {
        Plane::packed(plane_rows(&frame, 1, cw * 2, ch)?, storage.chroma, share)
    } else {
        let cb = plane_rows(&frame, 1, cw, ch)?;
        let cr = plane_rows(&frame, 2, cw, ch)?;
        let uv_bytes = (2 * cw)
            .checked_mul(ch)
            .ok_or("video chroma plane is too large")?;
        let mut chroma = storage.chroma;
        chroma.resize(uv_bytes, 0);
        for ((u, v), destination) in cb
            .rows()
            .zip(cr.rows())
            .zip(chroma.chunks_exact_mut(cw * 2))
        {
            for ((&u, &v), pixel) in u.iter().zip(v).zip(destination.as_chunks_mut::<2>().0) {
                *pixel = [u, v];
            }
        }
        Plane::Packed(chroma)
    };
    drop(frame);
    let mapped = (matches!(luma, Plane::Decoder(_)) || matches!(chroma, Plane::Decoder(_)))
        .then_some(mapped);
    Ok(Planes {
        size,
        mapped,
        luma,
        chroma,
    })
}

#[cfg(test)]
mod profile;
