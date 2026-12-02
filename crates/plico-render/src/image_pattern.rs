use crate::Error;
use std::path::PathBuf;

/// Parsed once, before any frames are drawn or files written.
pub(super) struct Pattern {
    before: String,
    after: String,
    width: usize,
    zero: bool,
}
impl Pattern {
    pub fn parse(pattern: &str) -> Result<Self, Error> {
        if pattern.contains('\0') {
            return Err(Error::ImagePattern);
        }
        let bytes = pattern.as_bytes();
        let mut placeholder = None;
        let mut cursor = 0;
        while cursor < bytes.len() {
            if bytes[cursor] != b'%' {
                cursor += 1;
                continue;
            }
            if bytes.get(cursor + 1) == Some(&b'%') {
                cursor += 2;
                continue;
            }
            let start = cursor;
            cursor += 1;
            let zero = bytes.get(cursor) == Some(&b'0');
            if zero {
                cursor += 1;
            }
            let digits = cursor;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor += 1;
            }
            if bytes.get(cursor) != Some(&b'd') || placeholder.is_some() {
                return Err(Error::ImagePattern);
            }
            let width = if digits == cursor {
                0
            } else {
                pattern[digits..cursor]
                    .parse::<usize>()
                    .map_err(|_| Error::ImagePattern)?
            };
            placeholder = Some((start, cursor + 1, zero, width));
            cursor += 1;
        }
        let (start, end, zero, width) = placeholder.ok_or(Error::ImagePattern)?;
        // A numeric field larger than a filesystem component cannot produce a usable name.
        if width > 255 {
            return Err(Error::ImagePattern);
        }
        Ok(Self {
            before: pattern[..start].replace("%%", "%"),
            after: pattern[end..].replace("%%", "%"),
            width,
            zero,
        })
    }
    pub fn path(&self, index: u64) -> PathBuf {
        let width = self.width;
        let number = if self.zero {
            format!("{index:0width$}")
        } else {
            format!("{index:width$}")
        };
        PathBuf::from(format!("{}{number}{}", self.before, self.after))
    }
}
