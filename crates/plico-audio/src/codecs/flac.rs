//! Skip non-audio FLAC metadata on seekable inputs, following MyGO
//! a770edf318e17f724afe8f294bca08e9d2cd1234 (audio/flac/flac.go).

use std::io::{self, Read, Seek, SeekFrom};
use symphonia::core::io::MediaSource;

const HEADER_SIZE: u64 = 42; // Signature, block header and 34-byte STREAMINFO.

pub(super) fn for_playback(
    mut source: Box<dyn MediaSource>,
) -> io::Result<(Box<dyn MediaSource>, bool)> {
    let Some(length) = source.byte_len().filter(|length| *length > HEADER_SIZE) else {
        return Ok((source, false));
    };
    if !source.is_seekable() || source.stream_position()? != 0 {
        return Ok((source, false));
    }

    let mut prefix = [0; 10];
    source.read_exact(&mut prefix)?;
    let start = crate::formats::id3_payload_offset(&prefix).unwrap_or(0);
    if start + HEADER_SIZE > length || (start == 0 && !prefix.starts_with(b"fLaC")) {
        source.rewind()?;
        return Ok((source, false));
    }

    let mut header = [0; HEADER_SIZE as usize];
    if start == 0 {
        header[..prefix.len()].copy_from_slice(&prefix);
        source.read_exact(&mut header[prefix.len()..])?;
    } else {
        source.seek(SeekFrom::Start(start))?;
        source.read_exact(&mut header)?;
    }
    if &header[..4] != b"fLaC" || header[4] & 0x7f != 0 || header[5..8] != [0, 0, 34] {
        source.rewind()?;
        return Ok((source, false));
    }

    let mut frames = start + HEADER_SIZE;
    if header[4] & 0x80 == 0 {
        loop {
            let mut block = [0; 4];
            source.read_exact(&mut block)?;
            let size = u64::from(u32::from_be_bytes([0, block[1], block[2], block[3]]));
            frames = frames
                .checked_add(4 + size)
                .filter(|end| *end <= length)
                .ok_or(io::ErrorKind::UnexpectedEof)?;
            source.seek(SeekFrom::Start(frames))?;
            if block[0] & 0x80 != 0 {
                break;
            }
        }
    } else if start == 0 {
        source.rewind()?;
        return Ok((source, true));
    }

    // Playback needs only STREAMINFO and the original frames. Make those
    // regions contiguous to the demuxer so rewind never has to parse tags.
    header[4] |= 0x80;
    Ok((
        Box::new(Playback {
            source,
            header,
            position: 0,
            skipped: frames - HEADER_SIZE,
            length: length - (frames - HEADER_SIZE),
        }),
        true,
    ))
}

struct Playback {
    source: Box<dyn MediaSource>,
    header: [u8; HEADER_SIZE as usize],
    position: u64,
    skipped: u64,
    length: u64,
}

impl Read for Playback {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = if self.position < HEADER_SIZE {
            (&self.header[self.position as usize..]).read(buf)?
        } else {
            self.source.read(buf)?
        };
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Playback {
    fn seek(&mut self, seek: SeekFrom) -> io::Result<u64> {
        let position = match seek {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
            SeekFrom::End(delta) => self.length.checked_add_signed(delta),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        let physical = position
            .max(HEADER_SIZE)
            .checked_add(self.skipped)
            .ok_or(io::ErrorKind::InvalidInput)?;
        self.source.seek(SeekFrom::Start(physical))?;
        self.position = position;
        Ok(position)
    }
}

impl MediaSource for Playback {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}
