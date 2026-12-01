//! GIF composition follows MyGO ui/gif.go (MIT, 2b2ff53d; licenses/MyGo-MIT.txt).
use crate::{FramePlayer, FramePlayerError};
use gif::{DisposalMethod, Frame};
use plico::Bitmap;
use snafu::Snafu;
use std::{io::Read, time::Duration};

// Bound persistent indexed storage and compositor workspace separately.
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_FRAMES: usize = 65_536;

#[derive(Debug, Snafu)]
enum GifError {
    #[snafu(display("GIF has no complete image"))]
    NoFrame,
    #[snafu(display("GIF exceeds the animation memory or frame budget"))]
    Limit,
    #[snafu(display("GIF frame lies outside the logical screen"))]
    Bounds,
    #[snafu(display("invalid GIF: {source}"))]
    Invalid { source: gif::DecodingError },
}

impl FramePlayer<Bitmap> {
    /// Open GIF file bytes. Indexed pixels are retained and composited on demand
    /// without threads on both native and WebAssembly. Playback starts on the
    /// first image. Set looping on the player to repeat the clip.
    ///
    /// Accepts complete frames from truncated files. The file, indexed pixels
    /// with their local palettes, and one RGBA canvas are each limited to
    /// 128 MiB, with up to 65,536 frames. Rewinding replays the earlier
    /// disposals. Rendering the same frame reuses its immutable bitmap.
    pub fn from_gif(bytes: &[u8]) -> Result<Self, FramePlayerError> {
        let (mut compositor, ends) =
            Compositor::decode(bytes).map_err(|source| FramePlayerError::Decode {
                source: Box::new(source),
            })?;
        Self::from_indexed(ends, move |index| Ok(compositor.image(index)))
    }
}

struct Compositor {
    frames: Vec<Frame<'static>>,
    palette: Vec<u8>,
    width: usize,
    height: usize,
    canvas: Vec<u8>,
    saved: Vec<u8>,
    next: usize,
    current: Option<Bitmap>,
}

impl Compositor {
    fn decode(bytes: &[u8]) -> Result<(Self, Vec<Duration>), GifError> {
        if bytes.len() > MAX_BYTES {
            return Err(GifError::Limit);
        }
        let prefix = complete_prefix(bytes).ok_or(GifError::NoFrame)?;
        let reader = gif::DecodeOptions::new()
            .read_info(prefix.chain(&[0x3b][..]))
            .map_err(|source| GifError::Invalid { source })?;
        let (mut width, mut height) = (usize::from(reader.width()), usize::from(reader.height()));
        let infer_size = width == 0 || height == 0;
        if infer_size {
            width = 0;
            height = 0;
        }
        let palette = reader.global_palette().unwrap_or_default().to_vec();
        let mut frames = Vec::new();
        let mut ends = Vec::new();
        let mut elapsed = Duration::ZERO;
        let mut retained = 0;
        for item in reader.into_iter() {
            let frame = item.map_err(|source| GifError::Invalid { source })?;
            if frame.width == 0 || frame.height == 0 {
                return Err(GifError::Bounds);
            }
            let right = usize::from(frame.left) + usize::from(frame.width);
            let bottom = usize::from(frame.top) + usize::from(frame.height);
            if infer_size {
                width = width.max(right);
                height = height.max(bottom);
            } else if right > width || bottom > height {
                return Err(GifError::Bounds);
            }
            retained += frame.buffer.len() + frame.palette.as_ref().map_or(0, Vec::len);
            if retained > MAX_BYTES || frames.len() == MAX_FRAMES {
                return Err(GifError::Limit);
            }
            elapsed += Duration::from_millis(if frame.delay <= 1 {
                100
            } else {
                u64::from(frame.delay) * 10
            });
            ends.push(elapsed);
            frames.push(frame);
        }
        let bytes = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(4))
            .filter(|n| *n > 0 && *n <= MAX_BYTES)
            .ok_or(GifError::Limit)?;
        Ok((
            Self {
                frames,
                palette,
                width,
                height,
                canvas: vec![0; bytes],
                saved: Vec::new(),
                next: 0,
                current: None,
            },
            ends,
        ))
    }

    fn image(&mut self, index: usize) -> Bitmap {
        if self.next == index + 1
            && let Some(current) = &self.current
        {
            return current.clone();
        }
        if self.next > index + 1 {
            self.canvas.fill(0);
            self.next = 0;
        }
        while self.next <= index {
            if self.next > 0 {
                let previous = &self.frames[self.next - 1];
                match previous.dispose {
                    DisposalMethod::Background => {
                        for row in rows(previous, self.width) {
                            self.canvas[row].fill(0);
                        }
                    }
                    DisposalMethod::Previous => self.canvas.copy_from_slice(&self.saved),
                    _ => {}
                }
            }
            let frame = &self.frames[self.next];
            if frame.dispose == DisposalMethod::Previous {
                self.saved.clone_from(&self.canvas);
            }
            let palette = frame.palette.as_deref().unwrap_or(&self.palette);
            for (row, indices) in
                rows(frame, self.width).zip(frame.buffer.chunks(usize::from(frame.width)))
            {
                for (pixel, &color) in self.canvas[row]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(indices)
                {
                    if Some(color) != frame.transparent {
                        let i = usize::from(color) * 3;
                        let rgb = palette.get(i..i + 3).unwrap_or(&[0, 0, 0]);
                        *pixel = [rgb[0], rgb[1], rgb[2], 255];
                    }
                }
            }
            self.next += 1;
        }
        let bitmap = Bitmap::from_rgba(self.width as u32, self.height as u32, self.canvas.clone())
            .expect("validated GIF canvas dimensions");
        self.current = Some(bitmap.clone());
        bitmap
    }
}

fn rows(frame: &Frame<'_>, width: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    (0..usize::from(frame.height)).map(move |y| {
        let start = ((usize::from(frame.top) + y) * width + usize::from(frame.left)) * 4;
        start..start + usize::from(frame.width) * 4
    })
}

// The GIF reader can finish producing the requested pixels before the end
// of their data sub-block. Only accept a frame once the terminator exists.
fn complete_prefix(bytes: &[u8]) -> Option<&[u8]> {
    fn table(flags: u8) -> usize {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        }
    }
    let mut i = 13 + table(*bytes.get(10)?);
    let mut end = None;
    while let Some(&block) = bytes.get(i) {
        match block {
            0x21 => i += 2,
            0x2c => {
                let Some(&flags) = bytes.get(i + 9) else {
                    break;
                };
                i += 11 + table(flags);
            }
            _ => break,
        }
        loop {
            let Some(&n) = bytes.get(i) else {
                return end.map(|n| &bytes[..n]);
            };
            i += usize::from(n) + 1;
            if n == 0 {
                break;
            }
        }
        if block == 0x2c {
            end = Some(i);
        }
    }
    end.map(|n| &bytes[..n])
}
