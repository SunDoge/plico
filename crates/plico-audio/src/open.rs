//! Probe encoded audio by content; a caller can supply a file or an owned byte cursor.
use crate::{Decoder, Error, Result, WavDecoder};
use std::io::{Read, Seek, SeekFrom};

/// Open from the current stream position. PCM WAVE is always available.
/// Enable the `codecs` feature for compressed audio.
pub fn open_decoder<R: Read + Seek + Send + Sync + 'static>(
    mut reader: R,
) -> Result<Box<dyn Decoder + Send>> {
    let start = reader.stream_position()?;
    let mut header = [0; 12];
    reader.read_exact(&mut header)?;
    reader.seek(SeekFrom::Start(start))?;
    if &header[..4] == b"RIFF" && &header[8..] == b"WAVE" {
        return Ok(Box::new(WavDecoder::new(reader)?));
    }
    #[cfg(feature = "codecs")]
    {
        let end = reader.seek(SeekFrom::End(0))?;
        reader.seek(SeekFrom::Start(start))?;
        let length = end.checked_sub(start).ok_or(Error::Invalid {
            reason: "invalid audio span",
        })?;
        let source = MediaSlice {
            reader,
            start,
            length,
        };
        Ok(Box::new(crate::CompressedDecoder::new(source)?))
    }
    #[cfg(not(feature = "codecs"))]
    Err(Error::Invalid {
        reason: "unrecognized WAVE signature (compressed formats require codecs)",
    })
}

#[cfg(feature = "codecs")]
struct MediaSlice<R> {
    reader: R,
    start: u64,
    length: u64,
}

#[cfg(feature = "codecs")]
impl<R: Read> Read for MediaSlice<R> {
    fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
        self.reader.read(dst)
    }
}
#[cfg(feature = "codecs")]
impl<R: Seek> Seek for MediaSlice<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let invalid = || {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek outside audio stream",
            )
        };
        let absolute = match pos {
            SeekFrom::Start(offset) => self.start.checked_add(offset),
            SeekFrom::Current(delta) => self.reader.stream_position()?.checked_add_signed(delta),
            SeekFrom::End(delta) => (self.start + self.length).checked_add_signed(delta),
        }
        .filter(|&pos| pos >= self.start)
        .ok_or_else(invalid)?;
        self.reader
            .seek(SeekFrom::Start(absolute))?
            .checked_sub(self.start)
            .ok_or_else(invalid)
    }
}
#[cfg(feature = "codecs")]
impl<R: Read + Seek + Send + Sync> symphonia::core::io::MediaSource for MediaSlice<R> {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}

impl<T: Decoder + ?Sized> Decoder for Box<T> {
    fn channels(&self) -> u16 {
        (**self).channels()
    }
    fn sample_rate(&self) -> u32 {
        (**self).sample_rate()
    }
    fn frame_count(&self) -> Option<u64> {
        (**self).frame_count()
    }
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        (**self).read_samples(dst)
    }
    fn seek_frame(&mut self, frame: u64) -> Result<()> {
        (**self).seek_frame(frame)
    }
}
