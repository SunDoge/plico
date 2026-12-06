use super::GstreamerFrame;
use gstreamer as gst;
use gstreamer_video::{VideoFrameRef, VideoInfo, prelude::*};
use plico::Bitmap;
use std::{collections::VecDeque, time::Duration};

/// The mailbox owns the latest frame. Keep two retired frames as candidates
/// for reuse while the renderer or an analysis consumer catches up.
#[derive(Default)]
pub(super) struct RgbaFrames {
    caps: Option<(gst::Caps, VideoInfo)>,
    retired: VecDeque<Bitmap>,
}

impl RgbaFrames {
    pub(super) fn decode(&mut self, sample: &gst::Sample) -> Result<GstreamerFrame, String> {
        let caps = sample.caps().ok_or("video frame has no caps")?;
        if self
            .caps
            .as_ref()
            .is_none_or(|(previous, _)| previous.as_ref() != caps)
        {
            let info = VideoInfo::from_caps(caps).map_err(|error| error.to_string())?;
            self.caps = Some((caps.to_owned(), info));
        }
        let (_, info) = self.caps.as_ref().expect("validated video caps");
        let buffer = sample.buffer().ok_or("video frame has no buffer")?;
        let mapped = VideoFrameRef::from_buffer_ref_readable(buffer, info)
            .map_err(|error| error.to_string())?;
        let image = self.bitmap(&mapped)?;
        Ok(GstreamerFrame {
            image,
            timestamp: stream_timestamp(sample, buffer),
        })
    }

    pub(super) fn bitmap<T>(&mut self, mapped: &VideoFrameRef<T>) -> Result<Bitmap, String> {
        let dimensions = [mapped.width(), mapped.height()];
        let row = (dimensions[0] as usize)
            .checked_mul(4)
            .ok_or("video row is too large")?;
        let height = dimensions[1] as usize;
        let rows = plane_rows(mapped, 0, row, height)?;
        let size = row.checked_mul(height).ok_or("video frame is too large")?;
        let mut pixels = self.take_pixels(dimensions, size);
        rows.copy_to(&mut pixels);
        Bitmap::from_rgba(dimensions[0], dimensions[1], pixels).map_err(|error| error.to_string())
    }

    pub(super) fn recycle(&mut self, image: Bitmap) {
        if self.retired.len() == 2 {
            self.retired.pop_front();
        }
        self.retired.push_back(image);
    }

    pub(super) fn release_retired(&mut self) {
        self.retired.clear();
    }

    fn take_pixels(&mut self, dimensions: [u32; 2], size: usize) -> Vec<u8> {
        for _ in 0..self.retired.len() {
            let frame = self.retired.pop_front().expect("retired video frame");
            if frame.dimensions() != dimensions {
                continue;
            }
            match frame.try_into_rgba() {
                Ok(mut pixels) => {
                    pixels.clear();
                    return pixels;
                }
                Err(shared) => self.retired.push_back(shared),
            }
        }
        Vec::with_capacity(size)
    }
}

pub(super) fn stream_timestamp(sample: &gst::Sample, buffer: &gst::BufferRef) -> Option<Duration> {
    buffer
        .pts()
        .and_then(|pts| {
            sample
                .segment()
                .and_then(|segment| segment.downcast_ref::<gst::ClockTime>())
                .map_or(Some(pts), |segment| segment.to_stream_time(pts))
        })
        .map(|time| Duration::from_nanos(time.nseconds()))
}

pub(super) struct PlaneRows<'a> {
    bytes: &'a [u8],
    stride: usize,
    row: usize,
}

impl<'a> PlaneRows<'a> {
    #[cfg(feature = "gstreamer-wgpu")]
    pub(super) fn packed_len(&self) -> Option<usize> {
        (self.stride == self.row).then_some(self.bytes.len())
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = &'a [u8]> {
        self.bytes.chunks(self.stride).map(|line| &line[..self.row])
    }

    pub(super) fn copy_to(&self, pixels: &mut Vec<u8>) {
        if self.stride == self.row {
            pixels.extend_from_slice(self.bytes);
        } else {
            let rows = self.bytes.len().div_ceil(self.stride);
            pixels.reserve(rows * self.row);
            for row in self.rows() {
                pixels.extend_from_slice(row);
            }
        }
    }
}

pub(super) fn plane_rows<'a, T>(
    frame: &'a VideoFrameRef<T>,
    plane: u32,
    row: usize,
    height: usize,
) -> Result<PlaneRows<'a>, String> {
    let stride = *frame
        .plane_stride()
        .get(plane as usize)
        .ok_or("missing video plane stride")?;
    let stride = usize::try_from(stride).map_err(|_| "negative video stride")?;
    if row == 0 || height == 0 || stride < row {
        return Err("invalid video plane dimensions or stride".into());
    }
    let bytes = frame.plane_data(plane).map_err(|error| error.to_string())?;
    let last = stride
        .checked_mul(height - 1)
        .and_then(|offset| offset.checked_add(row))
        .ok_or("video frame stride overflows")?;
    let bytes = bytes.get(..last).ok_or("truncated video frame plane")?;
    Ok(PlaneRows { bytes, stride, row })
}

#[cfg(test)]
mod profile;
