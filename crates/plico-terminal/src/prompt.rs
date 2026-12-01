//! Shell prompt rows and Alt-click cursor motion, following MyGO plugins/terminal/prompt.go.

use rio_vt::crosswords::grid::row::SemanticPrompt;

use super::*;

/// Shell integration metadata attached to a visible terminal row.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TerminalPrompt {
    #[default]
    None,
    Start,
    Continuation,
}

impl TerminalPrompt {
    pub(super) fn next(self, row: &Row<Square>) -> Self {
        match row.semantic_prompt {
            SemanticPrompt::Prompt => Self::Start,
            SemanticPrompt::PromptContinuation => Self::Continuation,
            SemanticPrompt::None => self,
        }
    }

    pub(super) fn following(self, row: &Row<Square>) -> Self {
        if self != Self::None && wraps(row) {
            Self::Continuation
        } else {
            Self::None
        }
    }
}

fn wraps(row: &Row<Square>) -> bool {
    row.inner.last().is_some_and(|square| square.wrapline())
}

/// Include a soft-wrapped prompt whose first row is above the viewport.
pub(super) fn prompt_at(terminal: &Terminal, mut line: i32) -> TerminalPrompt {
    let mut wrapped = false;
    loop {
        let mark = TerminalPrompt::None.next(&terminal.grid[Line(line)]);
        if mark != TerminalPrompt::None {
            return if wrapped {
                TerminalPrompt::Continuation
            } else {
                mark
            };
        }
        if line <= -(terminal.history_size() as i32) || !wraps(&terminal.grid[Line(line - 1)]) {
            return TerminalPrompt::None;
        }
        line -= 1;
        wrapped = true;
    }
}

impl TerminalWidget {
    /// Scroll to the next or previous marked prompt in the shell history.
    pub fn scroll_to_prompt(&mut self, forward: bool) -> bool {
        let mut term = self.terminal.lock();
        if term.mode().contains(Mode::ALT_SCREEN) {
            return false;
        }
        let before = term.display_offset();
        term.scroll_to_prompt(forward);
        term.display_offset() != before
    }

    pub(super) fn click_to_move(&mut self, x: f64, y: f64) -> bool {
        let term = self.terminal.lock();
        if self.exit_reported
            || term.mode().contains(Mode::ALT_SCREEN)
            || term.display_offset() != 0
        {
            return false;
        }
        let cursor = term.grid.cursor.pos;
        let (target, _) = self.pointer_cell(x, y, 0);
        let mut top = cursor.row.0;
        if prompt_at(&term, top) == TerminalPrompt::None {
            return false;
        }
        while top > 0
            && term.grid[Line(top)].semantic_prompt != SemanticPrompt::Prompt
            && (term.grid[Line(top)].semantic_prompt == SemanticPrompt::PromptContinuation
                || wraps(&term.grid[Line(top - 1)]))
        {
            top -= 1;
        }
        if target.row.0 < top {
            return false;
        }
        let mut cursor_offset = 0;
        let mut target_offset = 0;
        let mut offset = 0;
        let mut prompt = prompt_at(&term, top);
        for line in top..=cursor.row.0.max(target.row.0) {
            let row = &term.grid[Line(line)];
            prompt = prompt.next(row);
            if prompt == TerminalPrompt::None || (line != top && prompt == TerminalPrompt::Start) {
                return false;
            }
            let wrapped = wraps(row);
            let columns = RowOffsets::measure(&term, line, cursor, target, wrapped);
            if line == cursor.row.0 {
                cursor_offset = offset + columns.cursor;
            }
            if line == target.row.0 {
                target_offset = offset + columns.target;
            }
            offset += columns.used + usize::from(!wrapped);
            prompt = prompt.following(row);
        }
        let direction = if target_offset < cursor_offset {
            "ArrowLeft"
        } else {
            "ArrowRight"
        };
        let sequence = cursor_key_sequence(direction, term.mode(), 1).expect("arrow key");
        drop(term);
        let count = target_offset.abs_diff(cursor_offset);
        if count != 0 {
            self.send_bytes(sequence.repeat(count));
        }
        true
    }
}

/// Positions in shell characters, which can differ from both grid cells and bytes.
struct RowOffsets {
    used: usize,
    cursor: usize,
    target: usize,
}

impl RowOffsets {
    fn measure(terminal: &Terminal, line: i32, cursor: Pos, target: Pos, wrapped: bool) -> Self {
        let mut result = Self {
            used: 0,
            cursor: 0,
            target: 0,
        };
        let mut count = 0;
        for (col, square) in terminal.grid[Line(line)].inner.iter().enumerate() {
            if matches!(square.wide(), Wide::Spacer | Wide::LeadingSpacer) {
                continue;
            }
            for ch in terminal.grid.cell_text(Pos::new(Line(line), Column(col))) {
                count += 1;
                let ink =
                    square.content_tag() == ContentTag::Codepoint && ch != ' ' && !ch.is_control();
                if wrapped || ink || (cursor.row.0 == line && col < cursor.col.0) {
                    result.used = count;
                }
                result.cursor += usize::from(col < cursor.col.0);
                result.target += usize::from(col < target.col.0);
            }
        }
        result.cursor = result.cursor.min(result.used);
        result.target = result.target.min(result.used);
        result
    }
}
