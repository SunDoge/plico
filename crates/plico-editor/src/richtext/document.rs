// Adapted from MyGO ui/richtext/document.go and commands.go.
use super::{Attachment, Attributes, ListKind, OBJECT_REPLACEMENT, ParagraphStyle, Text};
use plico::Align;
use std::{
    collections::VecDeque,
    ops::Range,
    sync::{Arc, Mutex},
    time::Duration,
};

const UNDO_LIMIT: usize = 200;
type ParagraphId = Box<dyn FnMut() -> String + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatState {
    Off,
    On,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineFormat {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Code,
}

impl InlineFormat {
    fn active(self, attributes: &Attributes) -> bool {
        match self {
            Self::Bold => attributes.bold(),
            Self::Italic => attributes.italic,
            Self::Underline => attributes.underline,
            Self::Strikethrough => attributes.strikethrough,
            Self::Code => attributes.code,
        }
    }

    fn set(self, attributes: &mut Attributes, enabled: bool) {
        match self {
            Self::Bold => attributes.weight = if enabled { 700 } else { 0 },
            Self::Italic => attributes.italic = enabled,
            Self::Underline => attributes.underline = enabled,
            Self::Strikethrough => attributes.strikethrough = enabled,
            Self::Code => attributes.code = enabled,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Formatting {
    pub attributes: Attributes,
    pub bold: FormatState,
    pub italic: FormatState,
    pub underline: FormatState,
    pub strikethrough: FormatState,
    pub code: FormatState,
    pub link: String,
    pub paragraph: ParagraphStyle,
    pub paragraphs_mixed: bool,
}

impl Formatting {
    pub fn inline(&self, format: InlineFormat) -> FormatState {
        match format {
            InlineFormat::Bold => self.bold,
            InlineFormat::Italic => self.italic,
            InlineFormat::Underline => self.underline,
            InlineFormat::Strikethrough => self.strikethrough,
            InlineFormat::Code => self.code,
        }
    }
}

/// A shared attributed document. Selection endpoints count Unicode scalar
/// values. Snapshots of the text remain valid across subsequent edits.
#[derive(Clone)]
pub struct Document(Arc<Mutex<State>>);

#[derive(Clone)]
struct Snapshot {
    text: Text,
    selection: [usize; 2],
    typing: Option<Attributes>,
}

struct State {
    current: Snapshot,
    revision: u64,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    paragraph_id: Option<ParagraphId>,
    last_typing: Option<Duration>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new(Text::default())
    }
}

impl Document {
    pub fn new(text: Text) -> Self {
        let selection = [text.len(); 2];
        Self(Arc::new(Mutex::new(State {
            current: Snapshot {
                text,
                selection,
                typing: None,
            },
            revision: 1,
            undo: VecDeque::new(),
            redo: Vec::new(),
            paragraph_id: None,
            last_typing: None,
        })))
    }

    pub fn text(&self) -> Text {
        self.0.lock().unwrap().current.text.clone()
    }

    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }

    pub(super) fn accessibility_snapshot(&self) -> (Text, u64, [usize; 2]) {
        let state = self.0.lock().unwrap();
        (
            state.current.text.clone(),
            state.revision,
            state.current.selection,
        )
    }

    pub(super) fn set_accessible_selection(&self, revision: u64, selection: [usize; 2]) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.revision != revision
            || selection
                .iter()
                .any(|&offset| offset > state.current.text.len())
        {
            return false;
        }
        state.current.selection = selection;
        state.current.typing = None;
        state.last_typing = None;
        true
    }

    pub(super) fn position_stamp(&self) -> (u64, [usize; 2]) {
        let state = self.0.lock().unwrap();
        (state.revision, state.current.selection)
    }

    pub(super) fn paste_if_current(
        &self,
        stamp: (u64, [usize; 2]),
        rich: Option<&Text>,
        plain: Option<String>,
    ) -> bool {
        let mut state = self.0.lock().unwrap();
        if (state.revision, state.current.selection) != stamp {
            return false;
        }
        if let Some(text) = rich {
            state.insert(text)
        } else if let Some(text) = plain {
            let attributes = state.current.typing_attributes();
            state.insert_string(normalize_newlines(text), attributes)
        } else {
            false
        }
    }

    pub(super) fn view_snapshot(&self) -> (Text, [usize; 2]) {
        let state = self.0.lock().unwrap();
        (state.current.text.clone(), state.current.selection)
    }

    pub(super) fn composition_snapshot(&self) -> (Text, [usize; 2], Attributes) {
        let state = self.0.lock().unwrap();
        let snapshot = &state.current;
        (
            snapshot.text.clone(),
            snapshot.selection,
            snapshot.typing_attributes(),
        )
    }

    pub(super) fn replace_range(&self, range: Range<usize>, value: &str) -> bool {
        let mut state = self.0.lock().unwrap();
        let start = range.start.min(state.current.text.len());
        let caret = start + value.chars().count();
        let attributes = state.current.typing_attributes();
        let text = state.current.text.replace_string(range, value, attributes);
        state.apply_replacement(text, start, caret)
    }

    pub(super) fn delete_preserving_selection(&self, range: Range<usize>) -> bool {
        let mut state = self.0.lock().unwrap();
        let start = range.start;
        let len = range.len();
        let selection = state
            .current
            .selection
            .map(|position| position - position.saturating_sub(start).min(len));
        let attributes = state.current.typing_attributes();
        let text = state.current.text.replace_string(range, "", attributes);
        let mut next = state.replacement(text, start, start);
        next.selection = selection;
        state.apply(next)
    }

    pub(super) fn insert_paragraph_break(&self, markdown: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        let snapshot = &state.current;
        let range = snapshot.span();
        let caret = snapshot.selection[1];
        let paragraph = snapshot.text.paragraph_range(caret);
        let (index, _, content) = snapshot.text.locate(caret);
        let mut style = content.style.clone();
        if range.is_empty() && paragraph.is_empty() {
            if style.list != ListKind::None && style.indent > 0 {
                style.indent -= 1;
            } else if style.list != ListKind::None {
                style.list = ListKind::None;
                style.checked = false;
            } else if style.quote {
                style.quote = false;
                style.quote_depth = 0;
            } else if style.code_block
                && index
                    .checked_sub(1)
                    .and_then(|i| snapshot.text.paragraph(i))
                    .is_some_and(|p| p.style.code_block)
            {
                style.code_block = false;
            }
            if style != content.style {
                return state.format_paragraphs(|paragraph| paragraph.clone_from(&style));
            }
        }
        let at_start = range.is_empty() && caret == paragraph.start && !paragraph.is_empty();
        let at_end = range.is_empty() && caret == paragraph.end;
        if markdown
            && at_end
            && !style.code_block
            && let Some(text) =
                super::markdown_shortcuts::fence(&snapshot.text, paragraph.start, paragraph.end)
        {
            return state.apply_replacement(text, paragraph.start, paragraph.start);
        }
        let attributes = snapshot.typing_attributes();
        let start = range.start;
        let text = snapshot
            .text
            .replace_string(range, "\n", attributes.clone());
        let style_at = if at_start { start } else { start + 1 };
        let text = text.format_paragraphs(style_at..style_at, |style| {
            if at_end {
                style.heading = 0;
            }
            style.checked = false;
        });
        let mut next = state.replacement(text, start, start + 1);
        next.typing = Some(attributes);
        state.apply(next)
    }

    pub fn set_text(&self, text: Text) {
        let mut state = self.0.lock().unwrap();
        let text = state.identify(&text, 0..text.paragraph_count());
        state.current = Snapshot {
            selection: [text.len(); 2],
            text,
            typing: None,
        };
        state.undo.clear();
        state.redo.clear();
        state.last_typing = None;
        state.revision += 1;
    }

    /// Name unnamed paragraphs now and on subsequent edits. The generator
    /// runs with the document locked, so it must not call document methods.
    pub fn identify_paragraphs(&self, generator: impl FnMut() -> String + Send + 'static) {
        let mut state = self.0.lock().unwrap();
        state.paragraph_id = Some(Box::new(generator));
        let text = state.current.text.clone();
        let named = state.identify(&text, 0..text.paragraph_count());
        if !named.same(&text) {
            state.current.text = named;
            state.revision += 1;
        }
    }

    pub fn stop_identifying_paragraphs(&self) {
        self.0.lock().unwrap().paragraph_id = None;
    }

    /// Anchor first, caret second, regardless of the selection direction.
    pub fn selection(&self) -> [usize; 2] {
        self.0.lock().unwrap().current.selection
    }

    pub fn set_selection(&self, anchor: usize, caret: usize) {
        let mut state = self.0.lock().unwrap();
        let len = state.current.text.len();
        state.current.selection = [anchor.min(len), caret.min(len)];
        state.current.typing = None;
        state.last_typing = None;
    }

    pub fn typing_attributes(&self) -> Attributes {
        self.0.lock().unwrap().current.typing_attributes()
    }

    pub fn set_typing_attributes(&self, mut attributes: Attributes) {
        attributes.attachment = None;
        let mut state = self.0.lock().unwrap();
        state.current.typing = Some(attributes);
        state.last_typing = None;
    }

    pub fn formatting(&self) -> Formatting {
        self.0.lock().unwrap().current.formatting()
    }

    /// Apply one undoable change to the selected runs, or change only the
    /// attributes of the next insertion when the selection is a caret.
    pub fn format(&self, update: impl FnMut(&mut Attributes)) -> bool {
        self.0.lock().unwrap().format(update)
    }

    pub fn toggle(&self, format: InlineFormat) -> bool {
        let mut state = self.0.lock().unwrap();
        let enabled = state.current.formatting().inline(format) != FormatState::On;
        state.format(|attributes| format.set(attributes, enabled))
    }

    pub fn set_link(&self, url: impl Into<String>) -> bool {
        let url = url.into();
        let mut state = self.0.lock().unwrap();
        let mut range = state.current.span();
        if range.is_empty() {
            let text = &state.current.text;
            let caret = range.start;
            range = link_range(text, caret);
            if range.is_empty() && caret > 0 {
                let preceding = link_range(text, caret - 1);
                if preceding.end == caret {
                    range = preceding;
                }
            }
            if range.is_empty() {
                if url.is_empty() {
                    return false;
                }
                let mut attributes = state.current.typing_attributes();
                attributes.link = url.clone();
                return state.insert_string(url, attributes);
            }
        }
        let text = state
            .current
            .text
            .format(range, |attributes| attributes.link.clone_from(&url));
        let next = Snapshot {
            text,
            typing: None,
            ..state.current.clone()
        };
        state.apply(next)
    }

    pub fn format_paragraphs(&self, update: impl FnMut(&mut ParagraphStyle)) -> bool {
        self.0.lock().unwrap().format_paragraphs(update)
    }

    pub fn set_heading(&self, level: u8) -> bool {
        self.format_paragraphs(|style| {
            style.heading = level.min(6);
            if level > 0 {
                style.list = ListKind::None;
                style.checked = false;
                style.code_block = false;
            }
        })
    }

    pub fn toggle_list(&self, kind: ListKind) -> bool {
        let mut state = self.0.lock().unwrap();
        let remove = state
            .current
            .selected_paragraphs()
            .all(|style| style.list == kind);
        state.format_paragraphs(|style| {
            if remove {
                style.list = ListKind::None;
                style.checked = false;
            } else {
                style.list = kind;
                style.heading = 0;
                style.code_block = false;
            }
        })
    }

    pub fn toggle_quote(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        let remove = state.current.selected_paragraphs().all(|style| style.quote);
        state.format_paragraphs(|style| {
            if remove || !style.quote {
                style.quote_depth = 0;
            }
            style.quote = !remove;
        })
    }

    pub fn toggle_code_block(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        let remove = state
            .current
            .selected_paragraphs()
            .all(|style| style.code_block);
        state.format_paragraphs(|style| {
            style.code_block = !remove;
            if style.code_block {
                style.heading = 0;
                style.list = ListKind::None;
                style.checked = false;
            }
        })
    }

    pub fn indent(&self, levels: i8) -> bool {
        self.format_paragraphs(|style| {
            style.indent = style.indent.saturating_add_signed(levels).min(8);
        })
    }

    pub fn set_align(&self, align: Align) -> bool {
        self.format_paragraphs(|style| style.align = align)
    }

    pub fn toggle_checked(&self, at: usize) -> bool {
        let mut state = self.0.lock().unwrap();
        let text = state.current.text.format_paragraphs(at..at, |style| {
            if style.list == ListKind::Tasks {
                style.checked = !style.checked;
            }
        });
        let next = Snapshot {
            text,
            ..state.current.clone()
        };
        state.apply(next)
    }

    pub fn insert_text(&self, text: impl Into<String>) -> bool {
        let text = normalize_newlines(text.into());
        let mut state = self.0.lock().unwrap();
        let attributes = state.current.typing_attributes();
        state.insert_string(text, attributes)
    }

    /// Insert typing with the host's logical time. Consecutive edits less
    /// than one second apart undo together until the selection moves.
    pub fn type_text(&self, text: impl Into<String>, now: Duration) -> bool {
        self.type_with_options(text.into(), now, false)
    }

    pub(super) fn type_with_options(&self, text: String, now: Duration, markdown: bool) -> bool {
        let text = normalize_newlines(text);
        let mut characters = text.chars();
        let typed = characters
            .next()
            .filter(|_| markdown && characters.next().is_none());
        let mut state = self.0.lock().unwrap();
        let attributes = state.current.typing_attributes();
        let range = state.current.span();
        let caret = range.start + text.chars().count();
        let start = range.start;
        let text = state.current.text.replace_string(range, text, attributes);
        let next = state.replacement(text, start, caret);
        let changed = state.apply_at(next, Some(now));
        if changed
            && let Some(typed) = typed
            && let Some(conversion) =
                super::markdown_shortcuts::typed(&state.current.text, caret, typed)
        {
            state.apply(Snapshot {
                text: conversion.text,
                selection: [conversion.caret; 2],
                typing: conversion.typing,
            });
        }
        changed
    }

    pub fn break_undo_coalescing(&self) {
        self.0.lock().unwrap().last_typing = None;
    }

    pub fn insert(&self, text: &Text) -> bool {
        self.0.lock().unwrap().insert(text)
    }

    pub fn insert_attachment(&self, attachment: Attachment) -> bool {
        let mut state = self.0.lock().unwrap();
        let mut attributes = state.current.typing_attributes().extending();
        attributes.attachment = Some(attachment);
        state.insert_string(OBJECT_REPLACEMENT.to_string(), attributes)
    }

    pub fn can_undo(&self) -> bool {
        !self.0.lock().unwrap().undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.0.lock().unwrap().redo.is_empty()
    }

    pub fn undo(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        let Some(mut before) = state.undo.pop_back() else {
            return false;
        };
        before.typing = None;
        let after = std::mem::replace(&mut state.current, before);
        state.redo.push(after);
        state.last_typing = None;
        state.revision += 1;
        true
    }

    pub fn redo(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        let Some(mut after) = state.redo.pop() else {
            return false;
        };
        after.typing = None;
        let before = std::mem::replace(&mut state.current, after);
        state.undo.push_back(before);
        state.last_typing = None;
        state.revision += 1;
        true
    }
}

impl State {
    fn insert(&mut self, text: &Text) -> bool {
        let range = self.current.span();
        let start = range.start;
        let caret = start + text.len();
        let text = self.current.text.replace(range, text);
        self.apply_replacement(text, start, caret)
    }

    fn identify(&mut self, text: &Text, paragraphs: Range<usize>) -> Text {
        let Some(generate) = &mut self.paragraph_id else {
            return text.clone();
        };
        text.format_paragraph_indices(paragraphs, |style| {
            if style.id.is_empty() {
                style.id = generate();
            }
        })
    }

    fn apply(&mut self, next: Snapshot) -> bool {
        self.apply_at(next, None)
    }

    fn apply_at(&mut self, next: Snapshot, typing: Option<Duration>) -> bool {
        if self.current.text.same(&next.text) {
            return false;
        }
        let before = std::mem::replace(&mut self.current, next);
        let coalesced = !self.undo.is_empty()
            && typing
                .zip(self.last_typing)
                .and_then(|(now, previous)| now.checked_sub(previous))
                .is_some_and(|elapsed| elapsed < Duration::from_secs(1));
        if !coalesced {
            if self.undo.len() == UNDO_LIMIT {
                self.undo.pop_front();
            }
            self.undo.push_back(before);
        }
        self.redo.clear();
        self.last_typing = typing;
        self.revision += 1;
        true
    }

    fn format(&mut self, mut update: impl FnMut(&mut Attributes)) -> bool {
        let range = self.current.span();
        if range.is_empty() {
            let previous = self.current.typing_attributes();
            let mut attributes = previous.clone();
            update(&mut attributes);
            attributes.attachment = None;
            let changed = attributes != previous;
            self.current.typing = Some(attributes);
            if changed {
                self.last_typing = None;
            }
            return changed;
        }
        let text = self.current.text.format(range, update);
        self.apply(Snapshot {
            text,
            typing: None,
            ..self.current.clone()
        })
    }

    fn format_paragraphs(&mut self, update: impl FnMut(&mut ParagraphStyle)) -> bool {
        let text = self
            .current
            .text
            .format_paragraphs(self.current.span(), update);
        self.apply(Snapshot {
            text,
            ..self.current.clone()
        })
    }

    fn insert_string(&mut self, text: String, attributes: Attributes) -> bool {
        let range = self.current.span();
        let start = range.start;
        let caret = start + text.chars().count();
        let text = self.current.text.replace_string(range, text, attributes);
        self.apply_replacement(text, start, caret)
    }

    fn apply_replacement(&mut self, text: Text, start: usize, caret: usize) -> bool {
        let next = self.replacement(text, start, caret);
        self.apply(next)
    }

    fn replacement(&mut self, text: Text, start: usize, caret: usize) -> Snapshot {
        let paragraphs = text.locate(start).0..text.locate(caret).0 + 1;
        let text = self.identify(&text, paragraphs);
        Snapshot {
            text,
            selection: [caret; 2],
            typing: None,
        }
    }
}

impl Snapshot {
    fn span(&self) -> Range<usize> {
        self.selection[0].min(self.selection[1])..self.selection[0].max(self.selection[1])
    }

    fn typing_attributes(&self) -> Attributes {
        if let Some(attributes) = &self.typing {
            return attributes.clone();
        }
        let range = self.span();
        let start = range.start;
        if !range.is_empty() {
            let mut attributes = self.text.attributes_at(start).clone();
            attributes.attachment = None;
            return attributes;
        }
        let paragraph = self.text.paragraph_range(start);
        if start == paragraph.start {
            return self.text.attributes_at(start).extending();
        }
        let before = self.text.attributes_at(start - 1);
        let mut attributes = before.extending();
        if start < paragraph.end {
            let after = self.text.attributes_at(start);
            if before.link == after.link {
                attributes.link.clone_from(&before.link);
            }
            if before.tag == after.tag {
                attributes.tag.clone_from(&before.tag);
            }
            attributes.code = before.code && after.code;
        }
        attributes
    }

    fn selected_paragraphs(&self) -> impl Iterator<Item = &ParagraphStyle> {
        let range = self.text.paragraph_span(self.span());
        self.text
            .paragraphs_in(range)
            .map(|paragraph| &paragraph.style)
    }

    fn formatting(&self) -> Formatting {
        let range = self.span();
        let mut attributes = self.typing_attributes();
        let mut seen = false;
        let formats = [
            InlineFormat::Bold,
            InlineFormat::Italic,
            InlineFormat::Underline,
            InlineFormat::Strikethrough,
            InlineFormat::Code,
        ];
        let mut states = [FormatState::Off; 5];
        let mut link = attributes.link.clone();
        self.text.for_each_selected_run(range, |run| {
            if !seen {
                seen = true;
                attributes = run.clone();
                attributes.attachment = None;
                link.clone_from(&run.link);
                states = formats.map(|format| state_for(format.active(run)));
            } else {
                for (state, format) in states.iter_mut().zip(formats) {
                    if *state != state_for(format.active(run)) {
                        *state = FormatState::Mixed;
                    }
                }
                if link != run.link {
                    link.clear();
                }
            }
        });
        if !seen {
            states = formats.map(|format| state_for(format.active(&attributes)));
        }
        let mut paragraphs = self.selected_paragraphs();
        let paragraph = paragraphs.next().unwrap().clone();
        let paragraphs_mixed = paragraphs.any(|style| {
            let mut style = style.clone();
            style.id.clone_from(&paragraph.id);
            style != paragraph
        });
        let [bold, italic, underline, strikethrough, code] = states;
        Formatting {
            attributes,
            bold,
            italic,
            underline,
            strikethrough,
            code,
            link,
            paragraph,
            paragraphs_mixed,
        }
    }
}

fn state_for(enabled: bool) -> FormatState {
    if enabled {
        FormatState::On
    } else {
        FormatState::Off
    }
}

fn normalize_newlines(text: String) -> String {
    if text.contains(['\r', '\u{2029}']) {
        text.replace("\r\n", "\n").replace(['\r', '\u{2029}'], "\n")
    } else {
        text
    }
}

fn link_range(text: &Text, offset: usize) -> Range<usize> {
    let url = &text.attributes_at(offset).link;
    if url.is_empty() || offset >= text.len() {
        return offset..offset;
    }
    let paragraph = text.paragraph_range(offset);
    let mut start = offset;
    let mut end = offset;
    while start > paragraph.start && text.attributes_at(start - 1).link == *url {
        start -= 1;
    }
    while end < paragraph.end && text.attributes_at(end).link == *url {
        end += 1;
    }
    start..end
}
