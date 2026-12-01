//! APNG video behavior follows MyGO ui/apng.go (MIT, 2b2ff53d).
use crate::{DecodeResult, FramePlayer, FramePlayerError};
use plico::Bitmap;
use png::{BlendOp, ColorType, DisposeOp, FrameControl, Reader};
use std::{io::Cursor, sync::Arc, time::Duration};

type Stream = Reader<Cursor<Arc<[u8]>>>;
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_FRAMES: u32 = 65_536;

impl FramePlayer<Bitmap> {
    /// Play an animated PNG from file bytes, or a still PNG as a single 100 ms
    /// frame. Compressed data stays in memory; pixels are decoded as needed.
    /// The caller controls looping. A separate default (poster) image is skipped.
    pub fn from_apng(bytes: &[u8]) -> Result<Self, FramePlayerError> {
        let (mut decoder, ends) =
            Decoder::open(bytes).map_err(|source| FramePlayerError::Decode { source })?;
        Self::from_indexed(ends, move |index| decoder.image(index))
    }
}

struct Decoder {
    bytes: Arc<[u8]>,
    stream: Option<Stream>,
    canvas: Vec<u8>,
    saved: Vec<u8>,
    scratch: Vec<u8>,
    previous: Option<FrameControl>,
    dimensions: [u32; 2],
    next: usize,
    current: Option<Bitmap>,
}

fn stream(bytes: Arc<[u8]>) -> DecodeResult<Stream> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    Ok(decoder.read_info()?)
}

impl Decoder {
    fn open(bytes: &[u8]) -> DecodeResult<(Self, Vec<Duration>)> {
        if bytes.len() > MAX_BYTES {
            return Err(png::DecodingError::LimitsExceeded.into());
        }
        let bytes: Arc<[u8]> = bytes.into();
        let mut metadata = stream(bytes.clone())?;
        let info = metadata.info();
        let dimensions = [info.width, info.height];
        let canvas_bytes = u64::from(info.width)
            .checked_mul(u64::from(info.height))
            .and_then(|n| n.checked_mul(4))
            .filter(|n| *n > 0 && *n <= MAX_BYTES as u64)
            .ok_or(png::DecodingError::LimitsExceeded)? as usize;
        let mut ends = Vec::new();
        if let Some(animation) = info.animation_control {
            if animation.num_frames > MAX_FRAMES {
                return Err(png::DecodingError::LimitsExceeded.into());
            }
            let mut elapsed = Duration::ZERO;
            for i in 0..animation.num_frames {
                let frame = match (i, metadata.info().frame_control) {
                    (0, Some(frame)) => frame,
                    _ => *metadata.next_frame_info()?,
                };
                let denominator = if frame.delay_den == 0 {
                    100
                } else {
                    u64::from(frame.delay_den)
                };
                let delay =
                    Duration::from_nanos(u64::from(frame.delay_num) * 1_000_000_000 / denominator);
                elapsed += if delay <= Duration::from_millis(10) {
                    Duration::from_millis(100)
                } else {
                    delay
                };
                ends.push(elapsed);
            }
        } else {
            ends.push(Duration::from_millis(100));
        }
        Ok((
            Self {
                bytes,
                stream: None,
                canvas: vec![0; canvas_bytes],
                saved: Vec::new(),
                scratch: Vec::new(),
                previous: None,
                dimensions,
                next: 0,
                current: None,
            },
            ends,
        ))
    }

    fn image(&mut self, index: usize) -> DecodeResult<Bitmap> {
        if self.next == index + 1
            && let Some(bitmap) = &self.current
        {
            return Ok(bitmap.clone());
        }
        if self.stream.is_none() || self.next > index {
            let mut reader = stream(self.bytes.clone())?;
            if reader.info().animation_control.is_some() && reader.info().frame_control.is_none() {
                reader.next_frame_info()?;
            }
            self.stream = Some(reader);
            self.next = 0;
            self.canvas.fill(0);
            self.previous = None;
        }
        while self.next <= index {
            if let Err(error) = self.draw_next() {
                self.stream = None;
                self.current = None;
                return Err(error);
            }
            self.next += 1;
        }
        let [width, height] = self.dimensions;
        let bitmap = Bitmap::from_rgba(width, height, self.canvas.clone())?;
        self.current = Some(bitmap.clone());
        Ok(bitmap)
    }

    fn draw_next(&mut self) -> DecodeResult<()> {
        let reader = self.stream.as_mut().expect("active APNG stream");
        let bytes = reader
            .output_buffer_size()
            .filter(|n| *n <= MAX_BYTES)
            .ok_or(png::DecodingError::LimitsExceeded)?;
        self.scratch.resize(bytes, 0);
        let out = reader.next_frame(&mut self.scratch)?;
        let info = reader.info();
        let frame = info.frame_control.unwrap_or(FrameControl {
            width: out.width,
            height: out.height,
            ..FrameControl::default()
        });
        let width = self.dimensions[0] as usize;
        if let Some(prev) = self.previous {
            match prev.dispose_op {
                DisposeOp::Background => {
                    for row in rows(prev, width) {
                        self.canvas[row].fill(0);
                    }
                }
                DisposeOp::Previous => self.canvas.copy_from_slice(&self.saved),
                DisposeOp::None => {}
            }
        }
        if frame.dispose_op == DisposeOp::Previous {
            self.saved.clone_from(&self.canvas);
        }
        // png expands Adam7 passes at full canvas stride, including subframes.
        let samples = out.color_type.samples();
        let stride = if info.interlaced {
            width * samples
        } else {
            out.line_size
        };
        for (y, row) in rows(frame, width).enumerate() {
            let src = &self.scratch[y * stride..y * stride + out.line_size];
            for (dst, s) in self.canvas[row]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src.chunks_exact(samples))
            {
                let pixel = match out.color_type {
                    ColorType::Rgba => [s[0], s[1], s[2], s[3]],
                    ColorType::Rgb => [s[0], s[1], s[2], 255],
                    ColorType::GrayscaleAlpha => [s[0], s[0], s[0], s[1]],
                    ColorType::Grayscale => [s[0], s[0], s[0], 255],
                    ColorType::Indexed => unreachable!("expanded PNG palette"),
                };
                if frame.blend_op == BlendOp::Source {
                    *dst = if pixel[3] == 0 { [0; 4] } else { pixel };
                } else {
                    over(dst, pixel);
                }
            }
        }
        self.previous = Some(frame);
        Ok(())
    }
}

fn rows(f: FrameControl, width: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    (0..f.height as usize).map(move |y| {
        let start = ((f.y_offset as usize + y) * width + f.x_offset as usize) * 4;
        start..start + f.width as usize * 4
    })
}
fn over(dst: &mut [u8; 4], src: [u8; 4]) {
    if src[3] == 0 {
        return;
    }
    if src[3] == 255 || dst[3] == 0 {
        *dst = src;
        return;
    }
    let source = u32::from(src[3]) * 255;
    let dest = u32::from(dst[3]) * (255 - u32::from(src[3]));
    let alpha = source + dest;
    for i in 0..3 {
        dst[i] =
            ((u32::from(src[i]) * source + u32::from(dst[i]) * dest + alpha / 2) / alpha) as u8;
    }
    dst[3] = ((alpha + 127) / 255) as u8;
}
