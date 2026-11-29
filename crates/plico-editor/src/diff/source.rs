use std::{
    borrow::Cow,
    ops::Range,
    sync::{Arc, OnceLock},
};

use floem_editor_core::xi_rope::Rope;
use imara_diff::{Algorithm, Diff, InternedInput};

use super::DiffHunk;

#[derive(Clone)]
pub(super) struct SourceText {
    pub(super) rope: Rope,
    flat: OnceLock<Arc<str>>,
}

impl std::fmt::Debug for SourceText {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SourceText")
            .field("bytes", &self.rope.len())
            .finish()
    }
}

impl PartialEq for SourceText {
    fn eq(&self, other: &Self) -> bool {
        self.rope.ptr_eq(&other.rope)
            || self.rope.len() == other.rope.len()
                && self
                    .rope
                    .iter_chunks(..)
                    .flat_map(str::bytes)
                    .eq(other.rope.iter_chunks(..).flat_map(str::bytes))
    }
}

impl Eq for SourceText {}

impl SourceText {
    pub(super) fn from_text(text: Arc<str>) -> Self {
        Self {
            rope: Rope::from(text.as_ref()),
            flat: OnceLock::from(text),
        }
    }

    pub(super) fn from_rope(rope: Rope) -> Self {
        Self {
            rope,
            flat: OnceLock::new(),
        }
    }

    pub(super) fn as_str(&self) -> &str {
        self.flat.get_or_init(|| self.rope.to_string().into())
    }

    pub(super) fn ends_with_newline(&self) -> bool {
        !self.rope.is_empty() && self.rope.byte_at(self.rope.len() - 1) == b'\n'
    }

    pub(super) fn line_count(&self, editor_lines: bool) -> usize {
        if self.rope.is_empty() {
            0
        } else {
            self.rope.line_of_offset(self.rope.len())
                + usize::from(editor_lines || !self.ends_with_newline())
        }
    }

    pub(super) fn line_bytes(&self, lines: Range<usize>) -> Range<usize> {
        self.rope.offset_of_line(lines.start)..self.rope.offset_of_line(lines.end)
    }

    pub(super) fn line(&self, index: usize) -> Cow<'_, str> {
        self.rope.slice_to_cow(self.line_bytes(index..index + 1))
    }

    fn tokens(&self, range: Range<usize>, editor_lines: bool) -> impl Iterator<Item = Token<'_>> {
        let bytes = self.line_bytes(range.clone());
        let terminal = editor_lines
            && range.end == self.line_count(true)
            && !range.is_empty()
            && self.ends_with_newline();
        self.rope
            .lines_raw(bytes)
            .take(range.len() - usize::from(terminal))
            .map(move |line| {
                Token(if editor_lines {
                    trim_ending(line)
                } else {
                    line
                })
            })
            .chain(terminal.then_some(Token(Cow::Borrowed(""))))
    }
}

pub(super) fn visible_line(line: &str) -> &str {
    line.strip_suffix('\n')
        .map_or(line, |line| line.strip_suffix('\r').unwrap_or(line))
}

fn trim_ending(line: Cow<'_, str>) -> Cow<'_, str> {
    match line {
        Cow::Borrowed(line) => Cow::Borrowed(visible_line(line)),
        Cow::Owned(mut line) => {
            line.truncate(visible_line(&line).len());
            Cow::Owned(line)
        }
    }
}

#[derive(Default, PartialEq, Eq, Hash)]
struct Token<'a>(Cow<'a, str>);

impl AsRef<[u8]> for Token<'_> {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

pub(super) fn compare_lines(
    text: &[SourceText; 2],
    ranges: [Range<usize>; 2],
    editor_lines: bool,
) -> Vec<DiffHunk> {
    let mut input = InternedInput::default();
    input.reserve(ranges[0].len() as u32, ranges[1].len() as u32);
    input.update_before(text[0].tokens(ranges[0].clone(), editor_lines));
    input.update_after(text[1].tokens(ranges[1].clone(), editor_lines));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    // Return owned hunks so the interner only lives for the comparison.
    diff.hunks()
        .map(|hunk| DiffHunk {
            old: ranges[0].start + hunk.before.start as usize
                ..ranges[0].start + hunk.before.end as usize,
            new: ranges[1].start + hunk.after.start as usize
                ..ranges[1].start + hunk.after.end as usize,
        })
        .collect()
}
