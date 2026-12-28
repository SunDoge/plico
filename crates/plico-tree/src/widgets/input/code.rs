//! Code editing rules from MyGO ui/onetimecode.go @ 492277acc, licenses/mygo-MIT.txt.
use super::{InputEdit, TextInputWidget};
use crate::EventResult;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct CodeOptions {
    pub length: usize,
    pub letters: bool,
    pub group_size: Option<usize>,
}

impl CodeOptions {
    pub fn filter(self, s: &str) -> String {
        s.chars()
            .map(|c| match c {
                '！'..='～' => (c as u32 - 0xff01 + 33) as u8 as char,
                _ => c,
            })
            .filter(|c| c.is_ascii_digit() || (self.letters && c.is_ascii_alphabetic()))
            .take(self.length)
            .collect()
    }

    // Share the same group boundaries with the slot renderer.
    pub fn group(self) -> usize {
        self.group_size
            .unwrap_or(if self.length == 6 { 3 } else { 0 })
    }
    pub fn center(self, index: usize, width: f32) -> f32 {
        let group = self.group();
        let separators = self
            .length
            .saturating_sub(1)
            .checked_div(group)
            .unwrap_or(0);
        let before = index.checked_div(group).unwrap_or(0);
        let stride = (width + 9. - 16. * separators as f32) / self.length as f32;
        (index as f32 + 0.5) * stride - 4.5 + 16. * before as f32
    }

    pub fn index(self, x: f32, width: f32) -> usize {
        (0..self.length)
            .min_by(|&a, &b| {
                (self.center(a, width) - x)
                    .abs()
                    .total_cmp(&(self.center(b, width) - x).abs())
            })
            .unwrap_or(0)
    }
}

impl TextInputWidget {
    pub(super) fn code_insert(
        &mut self,
        opt: CodeOptions,
        text: &str,
        replace: bool,
    ) -> EventResult {
        let revision = self.buffer.value_revision();
        let composing = self.is_composing();
        if composing {
            self.buffer.edit(InputEdit::ClearPreedit);
        }
        let mut input = opt.filter(text);
        let len = self.buffer.with_value(str::len);
        let whole = input.len() == opt.length;
        if whole || (replace && (!input.is_empty() || text.is_empty())) {
            self.buffer
                .edit_at(InputEdit::ReplaceAll(input.into()), self.now);
        } else if !input.is_empty() {
            let (head, anchor) = self.buffer.selection_bytes();
            let (mut a, mut b) = (head.min(anchor), head.max(anchor));
            if a == b {
                a = a.min(opt.length - 1);
                b = (a + input.len()).min(len);
            }
            input.truncate(opt.length.saturating_sub(len - (b - a)));
            self.buffer.edit(InputEdit::SelectRange(a, b));
            self.buffer
                .edit_user(InputEdit::Insert(input.into()), self.now, opt.length);
        }
        let completed =
            (whole || len < opt.length) && self.buffer.with_value(str::len) == opt.length;
        self.pending.code_completed |= completed;
        let mut reply = self.edit_result(revision, composing);
        reply.request_rebuild |= completed;
        reply
    }
}
