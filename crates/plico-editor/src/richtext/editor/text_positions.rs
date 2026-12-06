//! Paragraph-local scalar offsets, following MyGO's retained paragraph position maps.
//! Parley uses UTF-8 byte positions; the document uses Unicode scalar positions.

const STRIDE: usize = 64;
const MIN_INDEXED_BYTES: usize = 256;

pub(super) enum TextPositions {
    Ascii,
    Linear,
    Indexed(Box<[usize]>),
}

impl TextPositions {
    pub(super) fn new(text: &str) -> Self {
        if text.is_ascii() {
            return Self::Ascii;
        }
        if text.len() < MIN_INDEXED_BYTES {
            return Self::Linear;
        }
        Self::Indexed(
            text.char_indices()
                .step_by(STRIDE)
                .map(|(byte, _)| byte)
                .collect(),
        )
    }

    pub(super) fn byte_at(&self, text: &str, rune: usize) -> usize {
        let (base, local) = match self {
            Self::Ascii => return rune.min(text.len()),
            Self::Linear => (0, rune),
            Self::Indexed(checkpoints) => {
                let Some(&base) = checkpoints.get(rune / STRIDE) else {
                    return text.len();
                };
                (base, rune % STRIDE)
            }
        };
        text[base..]
            .char_indices()
            .nth(local)
            .map_or(text.len(), |(byte, _)| base + byte)
    }

    pub(super) fn rune_at(&self, text: &str, byte: usize) -> usize {
        let byte = text.floor_char_boundary(byte.min(text.len()));
        let (rune, start) = match self {
            Self::Ascii => return byte,
            Self::Linear => (0, 0),
            Self::Indexed(checkpoints) => {
                let block = checkpoints.partition_point(|&start| start <= byte) - 1;
                (block * STRIDE, checkpoints[block])
            }
        };
        rune + text[start..byte].chars().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_positions_match_utf8_for_ascii_short_and_indexed_text() {
        for text in [
            String::new(),
            "plain ASCII ".repeat(50),
            "e\u{301}漢🙂".to_owned(),
            "e\u{301}漢🙂\u{200b}العربية עברית\r\n".repeat(200),
        ] {
            let index = TextPositions::new(&text);
            let starts: Vec<_> = text
                .char_indices()
                .map(|(byte, _)| byte)
                .chain([text.len()])
                .collect();
            for (rune, &byte) in starts.iter().enumerate() {
                assert_eq!(index.byte_at(&text, rune), byte);
                assert_eq!(index.rune_at(&text, byte), rune);
            }
            for byte in 0..text.len() {
                let rune = starts.partition_point(|&start| start <= byte) - 1;
                assert_eq!(index.rune_at(&text, byte), rune);
            }
            assert_eq!(index.byte_at(&text, usize::MAX), text.len());
            assert_eq!(index.rune_at(&text, usize::MAX), starts.len() - 1);
        }
    }

    #[test]
    #[ignore = "manual CPU benchmark for paragraph offset lookups"]
    fn profile_richtext_position_lookup() {
        use std::{hint::black_box, time::Instant};

        let text = "Plico café עברית العربية 漢字 🙂 e\u{301}\u{200b}\n".repeat(4_000);
        let starts: Vec<_> = text.char_indices().map(|(byte, _)| byte).collect();
        let positions = TextPositions::new(&text);
        let queries: Vec<_> = (0..192)
            .map(|i| {
                let rune = (i * 8191 + starts.len() / 2) % starts.len();
                (rune, starts[rune])
            })
            .collect();
        let reference = TextPositions::Linear;
        let mut samples = [Vec::new(), Vec::new()];
        for trial in 0..120 {
            for path in [trial % 2, 1 - trial % 2] {
                let index = [&reference, &positions][path];
                let start = Instant::now();
                for &(rune, byte) in &queries {
                    assert_eq!(index.byte_at(&text, black_box(rune)), byte);
                    assert_eq!(index.rune_at(&text, black_box(byte)), rune);
                }
                let elapsed = start.elapsed();
                if trial >= 20 {
                    samples[path].push(elapsed);
                }
            }
        }
        for (name, mut timings) in ["linear", "indexed"].into_iter().zip(samples) {
            timings.sort_unstable();
            eprintln!(
                "{name}: {} bytes, {} query pairs, p50 {:?}, p95 {:?}",
                text.len(),
                queries.len(),
                timings[50],
                timings[95]
            );
        }
    }
}
