use crate::{Decoder, Error, Result};
use std::io::{Read, Seek, SeekFrom};

pub struct WavDecoder<R> {
    reader: R,
    channels: u16,
    rate: u32,
    width: usize,
    float: bool,
    start: u64,
    length: Option<u64>,
    position: u64,
    scratch: Vec<u8>,
}

impl<R: Read + Seek> WavDecoder<R> {
    /// Open a little-endian RIFF WAVE at the reader's current position.
    pub fn new(mut reader: R) -> Result<Self> {
        let mut header = [0; 12];
        reader.read_exact(&mut header)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Err(Error::Invalid {
                reason: "missing RIFF/WAVE header",
            });
        }
        let mut format = None;
        loop {
            let mut chunk = [0; 8];
            reader.read_exact(&mut chunk)?;
            let len = u32::from_le_bytes(chunk[4..].try_into().unwrap());
            let start = reader.stream_position()?;
            match &chunk[..4] {
                b"fmt " => {
                    if !(16..=65536).contains(&len) {
                        return Err(Error::Invalid {
                            reason: "invalid format chunk size",
                        });
                    }
                    let mut data = vec![0; len as usize];
                    reader.read_exact(&mut data)?;
                    let field = |i| u16::from_le_bytes([data[i], data[i + 1]]);
                    let codec = if field(0) == 0xfffe && len >= 40 {
                        field(24)
                    } else {
                        field(0)
                    };
                    let rate = u32::from_le_bytes(data[4..8].try_into().unwrap());
                    let bits = field(14);
                    if field(2) == 0
                        || rate == 0
                        || !matches!((codec, bits), (1, 8 | 16 | 24 | 32) | (3, 32 | 64))
                    {
                        return Err(Error::Invalid {
                            reason: "unsupported WAVE format",
                        });
                    }
                    format = Some((field(2), rate, usize::from(bits / 8), codec == 3));
                }
                b"data" => {
                    let (channels, rate, width, float) = format.ok_or(Error::Invalid {
                        reason: "data before format",
                    })?;
                    let length = (!matches!(len, 0 | u32::MAX))
                        .then(|| u64::from(len) / (u64::from(channels) * width as u64));
                    return Ok(Self {
                        reader,
                        channels,
                        rate,
                        width,
                        float,
                        start,
                        length,
                        position: 0,
                        scratch: Vec::new(),
                    });
                }
                _ => {}
            }
            let next = start
                .checked_add(u64::from(len) + u64::from(len & 1))
                .ok_or(Error::Invalid {
                    reason: "chunk offset overflow",
                })?;
            reader.seek(SeekFrom::Start(next))?;
        }
    }
}

impl<R: Read + Seek> Decoder for WavDecoder<R> {
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn frame_count(&self) -> Option<u64> {
        self.length
    }

    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let ch = usize::from(self.channels);
        let capacity = dst.len() / ch;
        if capacity == 0 {
            return Err(Error::Invalid {
                reason: "destination cannot hold a whole frame",
            });
        }
        let frames = self
            .length
            .map_or(capacity as u64, |n| n - self.position)
            .min(capacity as u64) as usize;
        let stride = ch * self.width;
        self.scratch.resize(
            frames.checked_mul(stride).ok_or(Error::Invalid {
                reason: "read size overflow",
            })?,
            0,
        );
        let mut used = 0;
        while used < self.scratch.len() {
            match self.reader.read(&mut self.scratch[used..]) {
                Ok(0) => break,
                Ok(n) => used += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            }
        }
        let frames = used / stride;
        let bytes = &self.scratch[..frames * stride];
        match (self.float, self.width) {
            (true, 4) => convert(dst, bytes, f32::from_le_bytes),
            (true, 8) => convert(dst, bytes, |sample| f64::from_le_bytes(sample) as f32),
            (_, 1) => convert(dst, bytes, |[sample]| (f32::from(sample) - 128.) / 128.),
            (_, 2) => convert(dst, bytes, |sample| {
                f32::from(i16::from_le_bytes(sample)) / 32768.
            }),
            (_, 3) => convert(dst, bytes, |[lo, mid, hi]| {
                i32::from_le_bytes([0, lo, mid, hi]) as f32 / 2147483648.
            }),
            (_, 4) => convert(dst, bytes, |sample| {
                i32::from_le_bytes(sample) as f32 / 2147483648.
            }),
            _ => unreachable!(),
        }
        self.position += frames as u64;
        Ok(frames * ch)
    }

    fn seek_frame(&mut self, frame: u64) -> Result<()> {
        let offset = frame
            .checked_mul(u64::from(self.channels) * self.width as u64)
            .and_then(|n| self.start.checked_add(n))
            .filter(|_| self.length.is_none_or(|len| frame <= len))
            .ok_or(Error::Invalid {
                reason: "seek out of range",
            })?;
        self.reader.seek(SeekFrom::Start(offset))?;
        self.position = frame;
        Ok(())
    }
}

fn convert<const WIDTH: usize>(dst: &mut [f32], bytes: &[u8], decode: impl Fn([u8; WIDTH]) -> f32) {
    let (samples, remainder) = bytes.as_chunks();
    debug_assert!(remainder.is_empty());
    for (out, &sample) in dst.iter_mut().zip(samples) {
        *out = decode(sample);
    }
}
