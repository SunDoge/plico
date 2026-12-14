//! Line-local caches inspired by MyGO ui/editor/{find,brackets}.go @492277acc.
//! Offsets inside entries are relative to the line so a splice never rebases the suffix.
use crate::{CodeEditorState, document::Document};
use floem_editor_core::buffer::{Buffer, rope_text::RopeText};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct Index {
    query: String,
    lines: Vec<Entry>,
}
#[derive(Default)]
struct Entry {
    hits: Option<Vec<usize>>,
    brackets: Option<Vec<(usize, u8)>>,
}

impl Index {
    pub fn invalidate(&mut self, start: usize, old: usize, new: usize, count: usize) {
        if self.lines.is_empty() {
            return;
        }
        if start + old > self.lines.len() || self.lines.len() - old + new != count {
            self.lines.clear();
        } else {
            self.lines
                .splice(start..start + old, (0..new).map(|_| Entry::default()));
        }
    }

    fn prepare(&mut self, buffer: &Buffer) {
        self.lines
            .resize_with(buffer.last_line() + 1, Entry::default);
    }

    fn find(&mut self, buffer: &Buffer, query: &str) -> Vec<Range<usize>> {
        self.prepare(buffer);
        if self.query != query {
            self.query = query.into();
            for entry in &mut self.lines {
                entry.hits = None;
            }
        }
        let mut result = Vec::new();
        for (n, entry) in self.lines.iter_mut().enumerate() {
            let hits = entry.hits.get_or_insert_with(|| {
                buffer
                    .line_content(n)
                    .match_indices(query)
                    .map(|(i, _)| i)
                    .collect()
            });
            if !hits.is_empty() {
                let base = buffer.offset_of_line(n);
                result.extend(hits.iter().map(|&i| base + i..base + i + query.len()));
            }
        }
        result
    }

    fn brackets(&mut self, buffer: &Buffer, n: usize) -> &[(usize, u8)] {
        self.lines[n].brackets.get_or_insert_with(|| {
            let line = buffer.line_content(n);
            let mut quote = None;
            let mut escape = false;
            let mut out = Vec::new();
            for (i, c) in line.bytes().enumerate() {
                if let Some(q) = quote {
                    if escape {
                        escape = false;
                    } else if c == b'\\' {
                        escape = true;
                    } else if c == q {
                        quote = None;
                    }
                } else if c == b'/' && line.as_bytes().get(i + 1) == Some(&b'/') {
                    break;
                } else if matches!(c, b'"' | b'\'' | b'`') {
                    quote = Some(c);
                } else if b"[]{}()".contains(&c) {
                    out.push((i, c));
                }
            }
            out
        })
    }
    fn matching(&mut self, buffer: &Buffer, offset: usize) -> Option<usize> {
        if offset >= buffer.len() {
            return None;
        }
        self.prepare(buffer);
        let line = buffer.line_of_offset(offset);
        let local = offset - buffer.offset_of_line(line);
        let &(_, c) = self
            .brackets(buffer, line)
            .iter()
            .find(|(i, _)| *i == local)?;
        let pairs = b"()[]{}";
        let pos = pairs.iter().position(|&b| b == c)?;
        let forward = pos % 2 == 0;
        let other = pairs[pos ^ 1];
        let mut depth = 0;
        for delta in 0..1000 {
            let n = if forward {
                line + delta
            } else {
                line.checked_sub(delta)?
            };
            if n > buffer.last_line() {
                break;
            }
            let base = buffer.offset_of_line(n);
            if forward && base > offset + 65536
                || !forward && buffer.offset_of_line(n + 1) + 65536 < offset
            {
                break;
            }
            let pairs = self.brackets(buffer, n);
            for k in 0..pairs.len() {
                let (index, b) = pairs[if forward { k } else { pairs.len() - 1 - k }];
                let at = base + index;
                if (forward && at <= offset) || (!forward && at >= offset) {
                    continue;
                }
                if at.abs_diff(offset) > 65536 {
                    return None;
                }
                if b == c {
                    depth += 1;
                }
                if b == other {
                    if depth == 0 {
                        return Some(at);
                    }
                    depth -= 1;
                }
            }
        }
        None
    }
}

impl CodeEditorState {
    /// Case-sensitive non-overlapping matches of a single-line literal, in UTF-8 bytes.
    pub fn find_literal(&self, query: &str) -> Vec<Range<usize>> {
        if query.is_empty() || query.contains(['\n', '\r']) {
            return Vec::new();
        }
        let mut doc = self.0.lock().unwrap();
        let Document { buffer, index, .. } = &mut *doc;
        index.find(buffer, query)
    }
    /// ASCII bracket at a UTF-8 byte offset. Skips line-local quotes and // comments.
    /// Bounded to 1000 lines and 64 KiB in either direction.
    pub fn matching_bracket(&self, offset: usize) -> Option<usize> {
        let mut doc = self.0.lock().unwrap();
        let Document { buffer, index, .. } = &mut *doc;
        index.matching(buffer, offset)
    }
}

impl Index {
    pub fn headers(
        &mut self,
        buffer: &Buffer,
        first: usize,
        indent: bool,
        limit: usize,
    ) -> Vec<usize> {
        let mut found = Vec::new();
        if limit == 0 || first == 0 || first > 50000 {
            return found;
        }
        self.prepare(buffer);
        let indentation = |n| {
            let text = buffer.line_content(n);
            text.bytes().position(|b| !b.is_ascii_whitespace())
        };
        let mut level = indentation(first).unwrap_or(usize::MAX);
        let mut depth = 0;
        for n in (0..first).rev() {
            if indent {
                if let Some(i) = indentation(n)
                    && i < level
                {
                    found.push(n);
                    level = i;
                }
                if level == 0 {
                    break;
                }
            } else {
                for &(_, c) in self.brackets(buffer, n).iter().rev() {
                    if b")]}".contains(&c) {
                        depth += 1;
                    } else if depth > 0 {
                        depth -= 1;
                    } else if found.last() != Some(&n) {
                        found.push(n);
                    }
                }
            }
            if found.len() == limit {
                break;
            }
        }
        found.reverse();
        found
    }
}

#[test]
fn splices_keep_suffix_hits_and_brackets() {
    let s = CodeEditorState::new("a{\n  \"}\" // }\n  item\n} item");
    let before = s.find_literal("item");
    let close = s.matching_bracket(1).unwrap();
    assert_eq!(s.matching_bracket(close), Some(1));
    assert_eq!(before.len(), 2);
    let ptr = s.0.lock().unwrap().index.lines[3]
        .hits
        .as_ref()
        .unwrap()
        .as_ptr();
    s.insert("新\n");
    {
        let d = s.0.lock().unwrap();
        let suffix = &d.index.lines[4];
        assert_eq!(suffix.hits.as_ref().unwrap().as_ptr(), ptr);
        assert!(suffix.brackets.is_some());
    }
    assert_eq!(s.matching_bracket(5), Some(close + 4));
    assert_eq!(s.find_literal("item")[1].start, before[1].start + 4);
    assert!(s.undo());
    assert_eq!(s.find_literal("item"), before);
    assert_eq!(s.matching_bracket(1), Some(close));
}
