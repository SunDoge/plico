//! Sparse Unicode position checkpoints for long paragraphs.
use crate::richtext::{Attributes, Paragraph, Run};
use std::{ops::Range, sync::OnceLock};

pub(super) const STRIDE: usize = 64;

pub(super) struct IndexedParagraph {
    pub(super) paragraph: Paragraph,
    checkpoints: OnceLock<Box<[Checkpoint]>>,
}

struct Checkpoint {
    units: usize,
    run: usize,
    byte: usize,
}

#[derive(Clone, Copy, Default)]
struct BytePosition {
    run: usize,
    offset: usize,
}

impl IndexedParagraph {
    pub(super) fn new(paragraph: Paragraph) -> Self {
        Self {
            paragraph,
            checkpoints: OnceLock::new(),
        }
    }

    fn collect_checkpoints(&self) -> Box<[Checkpoint]> {
        let mut checkpoints = Vec::new();
        let mut units = 0;
        let positions = self
            .paragraph
            .runs
            .iter()
            .enumerate()
            .flat_map(|(run, item)| {
                item.text
                    .char_indices()
                    .map(move |(byte, ch)| (run, byte, ch))
            });
        for (rune, (run, byte, ch)) in positions.enumerate() {
            if rune % STRIDE == 0 {
                checkpoints.push(Checkpoint { units, run, byte });
            }
            units += ch.len_utf16();
        }
        checkpoints.into_boxed_slice()
    }

    pub(super) fn boundary(&self, offset: usize, utf16: bool) -> (usize, usize) {
        if offset < STRIDE {
            let chars = self.paragraph.runs.iter().flat_map(|run| run.text.chars());
            return scan(chars, 0, 0, offset, utf16);
        }
        let checkpoints = self.checkpoints.get_or_init(|| self.collect_checkpoints());
        let block = if utf16 {
            checkpoints.partition_point(|mark| mark.units <= offset) - 1
        } else {
            (offset / STRIDE).min(checkpoints.len() - 1)
        };
        let mark = &checkpoints[block];
        let (first, rest) = self.paragraph.runs[mark.run..].split_first().unwrap();
        let chars = first.text[mark.byte..]
            .chars()
            .chain(rest.iter().flat_map(|run| run.text.chars()));
        scan(chars, block * STRIDE, mark.units, offset, utf16)
    }

    pub(super) fn visit_text(&self, range: Range<usize>, visit: impl FnMut(&str, &Attributes)) {
        let position = |offset| {
            if offset < STRIDE {
                return byte_position(&self.paragraph.runs, BytePosition::default(), offset);
            }
            let checkpoints = self.checkpoints.get_or_init(|| self.collect_checkpoints());
            let block = (offset / STRIDE).min(checkpoints.len() - 1);
            let mark = &checkpoints[block];
            byte_position(
                &self.paragraph.runs,
                BytePosition {
                    run: mark.run,
                    offset: mark.byte,
                },
                offset - block * STRIDE,
            )
        };
        visit_bytes(
            &self.paragraph.runs,
            position(range.start),
            position(range.end),
            visit,
        );
    }
}

pub(super) fn visit_text(runs: &[Run], range: Range<usize>, visit: impl FnMut(&str, &Attributes)) {
    let start = byte_position(runs, BytePosition::default(), range.start);
    let end = byte_position(runs, start, range.len());
    visit_bytes(runs, start, end, visit);
}

fn byte_position(runs: &[Run], start: BytePosition, mut remaining: usize) -> BytePosition {
    let mut base = start.offset;
    for (i, run) in runs.iter().enumerate().skip(start.run) {
        let text = &run.text[base..];
        if let Some((byte, _)) = text.char_indices().nth(remaining) {
            return BytePosition {
                run: i,
                offset: base + byte,
            };
        }
        remaining -= text.chars().count();
        base = 0;
    }
    BytePosition {
        run: runs.len(),
        offset: 0,
    }
}

fn visit_bytes(
    runs: &[Run],
    start: BytePosition,
    end: BytePosition,
    mut visit: impl FnMut(&str, &Attributes),
) {
    for (index, run) in runs
        .iter()
        .enumerate()
        .take(end.run.saturating_add(1))
        .skip(start.run)
    {
        let from = if index == start.run { start.offset } else { 0 };
        let to = if index == end.run {
            end.offset
        } else {
            run.text.len()
        };
        if from < to {
            visit(&run.text[from..to], &run.attributes);
        }
    }
}

pub(super) fn scan(
    chars: impl Iterator<Item = char>,
    mut runes: usize,
    mut units: usize,
    offset: usize,
    utf16: bool,
) -> (usize, usize) {
    for ch in chars {
        let next = units + ch.len_utf16();
        if (utf16 && next > offset) || (!utf16 && runes == offset) {
            break;
        }
        runes += 1;
        units = next;
    }
    (runes, units)
}

#[cfg(test)]
mod tests;
