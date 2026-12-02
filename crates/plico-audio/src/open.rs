//! Probe encoded audio by content; a caller can supply a file or an owned byte cursor.
use crate::{
    AudioReader, Decoder, Error, Result, Sound, Stream, WavDecoder,
    formats::{Format, probe},
};
#[cfg(feature = "codecs")]
use std::io::{Read, Seek, SeekFrom};
use std::{io::Cursor, sync::Arc};

/// Open a decoder at the reader's current position.
pub fn open_decoder(reader: impl AudioReader + 'static) -> Result<Box<dyn Decoder + Send>> {
    open_decoder_with_format(reader).map(|(decoder, _)| decoder)
}

/// Return the decoder and the name of the first matching format. With
/// `codecs`, an input recognized only by the extended Symphonia probe
/// is reported as `"symphonia"`.
pub fn open_decoder_with_format(
    mut reader: impl AudioReader + 'static,
) -> Result<(Box<dyn Decoder + Send>, &'static str)> {
    let (format, _payload) = probe(&mut reader)?;
    let (name, decoder): (_, Result<Box<dyn Decoder + Send>>) = match format {
        Some(Format::Wav) => ("wav", WavDecoder::new(reader).map(|d| Box::new(d) as _)),
        Some(Format::Custom(name, open)) => (name, open(Box::new(reader))),
        #[cfg(feature = "codecs")]
        Some(Format::Compressed(name)) => {
            // Symphonia indexes a standalone container from byte zero. Give
            // it the container after ID3 as an independently seekable slice.
            reader.seek(SeekFrom::Start(_payload))?;
            (name, compressed(reader))
        }
        #[cfg(feature = "codecs")]
        None => return compressed(reader).map(|decoder| (decoder, "symphonia")),
        #[cfg(not(feature = "codecs"))]
        None => return Err(Error::UnknownFormat),
    };
    decoder.map(|d| (d, name)).map_err(|source| Error::Format {
        name,
        source: Box::new(source),
    })
}

impl Sound {
    /// Open a local audio file and decode it completely for random access.
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let mut decoder = open_decoder(std::fs::File::open(path)?)?;
        Self::read(&mut decoder)
    }

    /// Decode registered audio into memory.
    pub fn decode(data: impl Into<Arc<[u8]>>) -> Result<Self> {
        let mut decoder = open_decoder(Cursor::new(data.into()))?;
        Self::read(&mut decoder)
    }
}

impl Stream {
    /// Open a registered format and predecode frames on the stream worker.
    pub fn open(reader: impl AudioReader + 'static) -> Result<Self> {
        Self::new(open_decoder(reader)?)
    }
}

#[cfg(feature = "codecs")]
fn compressed(mut reader: impl AudioReader + 'static) -> Result<Box<dyn Decoder + Send>> {
    let start = reader.stream_position()?;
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
