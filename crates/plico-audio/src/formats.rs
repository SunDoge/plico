//! Content sniffing adapted from MyGO audio/audio.go at 2b2ff53d (licenses/MyGo-MIT.txt).
use crate::{Decoder, Result};
use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{Arc, Mutex},
};

/// An owned, seekable input. Format openers receive it at the position at
/// which the caller opened the audio, including any ID3 tag.
pub trait AudioReader: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> AudioReader for T {}

type Opener = dyn Fn(Box<dyn AudioReader>) -> Result<Box<dyn Decoder + Send>> + Send + Sync;
#[derive(Clone)]
pub(crate) enum Format {
    Wav,
    #[cfg(feature = "codecs")]
    Compressed(&'static str),
    Custom(&'static str, Arc<Opener>),
}

struct Registration {
    magic: &'static [u8],
    format: Format,
}
static REGISTERED: Mutex<Vec<Registration>> = Mutex::new(Vec::new());

/// Register a decoder for the process lifetime. The first matching signature
/// wins. Built-in formats are registered first. Signatures are compared with
/// the first 16 bytes and each ASCII `?` accepts any single byte.
pub fn register_format(
    name: &'static str,
    magic: &'static [u8],
    open: impl Fn(Box<dyn AudioReader>) -> Result<Box<dyn Decoder + Send>> + Send + Sync + 'static,
) {
    REGISTERED.lock().unwrap().push(Registration {
        magic,
        format: Format::Custom(name, Arc::new(open)),
    });
}

fn matches(magic: &[u8], bytes: &[u8]) -> bool {
    magic.len() <= bytes.len() && magic.iter().zip(bytes).all(|(&m, &b)| m == b'?' || m == b)
}

fn identify(header: &[u8], registered: &[Registration]) -> Option<Format> {
    if header.is_empty() {
        return None;
    }
    if matches(b"RIFF????WAVE", header) {
        return Some(Format::Wav);
    }
    #[cfg(feature = "codecs")]
    {
        let name = match header {
            [b'f', b'L', b'a', b'C', ..] => Some("flac"),
            [b'O', b'g', b'g', b'S', ..] => Some("vorbis"),
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some("mp4"),
            [0xff, 0xf0 | 0xf1 | 0xf8 | 0xf9, ..] => Some("aac"),
            [b'I', b'D', b'3', ..] | [0xff, 0xfb | 0xfa | 0xf3 | 0xf2 | 0xe3 | 0xe2, ..] => {
                Some("mp3")
            }
            _ => None,
        };
        if let Some(name) = name {
            return Some(Format::Compressed(name));
        }
    }
    registered
        .iter()
        .find(|r| matches(r.magic, header))
        .map(|r| r.format.clone())
}

fn prefix(r: &mut impl Read, dst: &mut [u8]) -> io::Result<usize> {
    let mut count = 0;
    while count < dst.len() {
        match r.read(&mut dst[count..]) {
            Ok(0) => break,
            Ok(n) => count += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(count)
}

pub(crate) fn id3_payload_offset(header: &[u8]) -> Option<u64> {
    if header.len() < 10 || !header.starts_with(b"ID3") {
        return None;
    }
    let size = header[6..10]
        .iter()
        .fold(0u64, |value, byte| (value << 7) | u64::from(byte & 0x7f));
    Some(10 + size)
}

pub(crate) fn probe(reader: &mut impl AudioReader) -> io::Result<(Option<Format>, u64)> {
    let start = reader.stream_position()?;
    let mut head = [0; 16];
    let count = prefix(reader, &mut head)?;
    if count == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let mut after = [0; 16];
    let mut length = 0;
    let mut payload = start;
    if let Some(offset) =
        id3_payload_offset(&head[..count]).and_then(|size| start.checked_add(size))
        && reader.seek(SeekFrom::Start(offset)).is_ok()
    {
        payload = offset;
        length = prefix(reader, &mut after).unwrap_or(0);
    }
    reader.seek(SeekFrom::Start(start))?;
    let registered = REGISTERED.lock().unwrap();
    Ok(
        if let Some(format) = identify(&after[..length], &registered) {
            (Some(format), payload)
        } else {
            (identify(&head[..count], &registered), start)
        },
    )
}
