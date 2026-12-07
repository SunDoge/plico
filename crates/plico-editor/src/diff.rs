//! Source document comparison following MyGO's DiffView.
pub(crate) mod background;
mod incremental;
pub mod retained;
mod source;

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    sync::Arc,
};

use floem_editor_core::{line_ending::LineEnding, xi_rope::Rope};
use imara_diff::{Algorithm, Diff, InternedInput};
use plico::{Color, FontFamily, Key, TextSpan, prelude::*};

use crate::{
    CodeEditor, CodeEditorState,
    document::LineChange,
    projection::{self, EditorProjection, VisibleLine},
};

use background::{ComparisonService, PendingComparison};
use source::{SourceText, compare_lines, visible_line};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLayout {
    #[default]
    Split,
    Unified,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffInline {
    #[default]
    WordAlt,
    Word,
    WordLine,
    Character,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffIndicators {
    #[default]
    Bars,
    Signs,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffHunk {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// Which source document a line belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffSide {
    Old,
    New,
}

/// An inclusive selection of zero-based source lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffLineRange {
    pub side: DiffSide,
    pub start: usize,
    pub end: usize,
}

impl DiffLineRange {
    fn contains(self, side: DiffSide, line: usize) -> bool {
        self.side == side && (self.start..=self.end).contains(&line)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LineDrag {
    row: usize,
    side: DiffSide,
}

#[derive(Default)]
struct LineInput {
    row: usize,
    pointer_y: Option<f32>,
    press: Option<(LineDrag, usize, bool)>,
    held: bool,
    reached: Option<usize>,
    editor_clip: Option<[f32; 4]>,
    editor_row_top: Option<f32>,
    sideways_measurements: [Sideways; 2],
    editor_lines: Vec<VisibleLine>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sideways {
    viewport: f32,
    content: f32,
    offset: f32,
    bar_offset: f32,
    bar_observed: f32,
}

// Sizes come from validated layout and input; all fields are finite.
impl Eq for Sideways {}

impl Sideways {
    fn limit(self) -> f32 {
        if self.viewport > 0. && self.content > self.viewport {
            self.content + projection::SIDEWAYS_END_PADDING - self.viewport
        } else {
            0.
        }
    }

    fn scroll_to(&mut self, offset: f32) {
        self.offset = offset.clamp(0., self.limit());
    }
}

/// A slot immediately below a zero-based source line.
///
/// The renderer supplies the contents and their height. Keys identify
/// annotations on the same source line and side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffAnnotation {
    pub side: DiffSide,
    pub line: usize,
    pub key: Key,
}

#[derive(Default)]
struct Annotations<'a> {
    lines: HashMap<(DiffSide, usize), Vec<(usize, &'a DiffAnnotation)>>,
}

impl<'a> Annotations<'a> {
    fn new(annotations: &'a [DiffAnnotation]) -> Self {
        let mut result = Self::default();
        for (index, note) in annotations.iter().enumerate() {
            result
                .lines
                .entry((note.side, note.line))
                .or_default()
                .push((index, note));
        }
        result
    }

    fn at(&self, row: Row) -> [&[(usize, &'a DiffAnnotation)]; 2] {
        let lines = match row {
            Row::Common { old, new } => [Some(old), Some(new)],
            Row::Change { old, new, .. } | Row::Uncompared { old, new, .. } => [old, new],
            _ => [None; 2],
        };
        std::array::from_fn(|index| {
            let side = [DiffSide::Old, DiffSide::New][index];
            lines[index]
                .and_then(|line| self.lines.get(&(side, line)))
                .map(Vec::as_slice)
                .unwrap_or_default()
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Document {
    text: [SourceText; 2],
    hunks: Vec<DiffHunk>,
    editor_lines: bool,
}

/// Immutable comparison. Build this on a worker for large inputs and hand the
/// result back to the view. Switching layout or opening context reuses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffDocument(Arc<Document>);

impl DiffDocument {
    pub fn new(old: impl Into<Arc<str>>, new: impl Into<Arc<str>>) -> Self {
        Self::compare([old.into(), new.into()].map(SourceText::from_text), false)
    }

    fn compare(text: [SourceText; 2], editor_lines: bool) -> Self {
        let ranges = text.each_ref().map(|text| 0..text.line_count(editor_lines));
        let hunks = compare_lines(&text, ranges, editor_lines);
        Self(Arc::new(Document {
            text,
            hunks,
            editor_lines,
        }))
    }

    fn uncompared(text: [SourceText; 2]) -> Self {
        Self(Arc::new(Document {
            text,
            hunks: Vec::new(),
            editor_lines: true,
        }))
    }

    fn try_editor_edit(&self, text: &[SourceText; 2], change: Option<LineChange>) -> Option<Self> {
        let hunks = incremental::update(&self.0, text, change?)?;
        Some(Self(Arc::new(Document {
            text: text.clone(),
            hunks,
            editor_lines: true,
        })))
    }

    fn apply_editor_edit(&self, rope: Rope, change: Option<LineChange>) -> Self {
        let text = [self.0.text[0].clone(), SourceText::from_rope(rope)];
        self.try_editor_edit(&text, change)
            .unwrap_or_else(|| Self::compare(text, true))
    }

    pub fn hunks(&self) -> &[DiffHunk] {
        &self.0.hunks
    }

    /// Export the baseline as contiguous UTF-8, caching the result.
    pub fn old_text(&self) -> &str {
        self.0.text[0].as_str()
    }

    /// Export the current text as contiguous UTF-8, caching the result.
    pub fn new_text(&self) -> &str {
        self.0.text[1].as_str()
    }

    fn line_count(&self, side: usize) -> usize {
        self.0.text[side].line_count(self.0.editor_lines)
    }

    fn line_bytes(&self, side: usize, lines: Range<usize>) -> Range<usize> {
        self.0.text[side].line_bytes(lines)
    }

    fn line(&self, side: usize, index: usize) -> Cow<'_, str> {
        self.0.text[side].line(index)
    }

    fn line_end(&self, side: usize, line: usize) -> usize {
        self.line_bytes(side, line..line + 1).start + visible_line(&self.line(side, line)).len()
    }

    fn hunk_edit(
        &self,
        target: usize,
        to: Range<usize>,
        from: Range<usize>,
    ) -> (Range<usize>, String) {
        let source = 1 - target;
        let mut range = self.line_bytes(target, to.clone());
        let source_bytes = self.line_bytes(source, from.clone());
        if !self.0.editor_lines || self.0.text[target].rope.is_empty() {
            return (
                range,
                self.0.text[source]
                    .rope
                    .slice_to_cow(source_bytes)
                    .into_owned(),
            );
        }
        let replacement = if from.is_empty() {
            Cow::Borrowed("")
        } else {
            self.0.text[source]
                .rope
                .slice_to_cow(source_bytes.start..self.line_end(source, from.end - 1))
        };
        let count = self.line_count(target);
        let first = self.line(target, 0);
        let ending = if first.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !to.is_empty() && !from.is_empty() {
            range.end = self.line_end(target, to.end - 1);
        } else if !to.is_empty() && to.end == count && to.start > 0 {
            range.start = self.line_end(target, to.start - 1);
        } else if to.is_empty() && to.start < count {
            return (range, format!("{replacement}{ending}"));
        } else if to.is_empty() {
            return (range, format!("{ending}{replacement}"));
        }
        (range, replacement.into_owned())
    }
}

/// How to resolve one changed block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffReviewAction {
    /// Copy the new lines to the baseline.
    Keep,
    /// Restore the baseline lines in the new text.
    Revert,
}

/// A request bound to the immutable comparison it was made against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffReviewRequest {
    document: DiffDocument,
    hunk_index: usize,
    editor_ending: Option<LineEnding>,
    pub action: DiffReviewAction,
}

/// A resolved request and the comparison produced by it.
#[derive(Debug)]
pub struct DiffReviewResult {
    request: DiffReviewRequest,
    document: DiffDocument,
    range: Range<usize>,
    replacement: String,
}

impl DiffReviewResult {
    pub fn document(&self) -> &DiffDocument {
        &self.document
    }
}

impl DiffReviewRequest {
    pub fn hunk_index(&self) -> usize {
        self.hunk_index
    }

    pub fn hunk(&self) -> &DiffHunk {
        &self.document.hunks()[self.hunk_index]
    }

    /// Resolve this request into a fresh document, preserving line endings.
    /// This can run on a worker before calling `DiffState::finish_review`.
    pub fn resolve(self) -> DiffReviewResult {
        let hunk = self.hunk();
        let target = usize::from(self.action == DiffReviewAction::Revert);
        let lines = [&hunk.old, &hunk.new];
        let (range, mut replacement) =
            self.document
                .hunk_edit(target, lines[target].clone(), lines[1 - target].clone());
        if target == 1
            && let Some(ending) = self.editor_ending
        {
            replacement = ending.normalize(&Rope::from(replacement)).to_string();
        }
        let mut text = self.document.0.text.clone();
        let mut edited = text[target].rope.clone();
        edited.edit(range.clone(), replacement.as_str());
        let change = (target == 1 && self.document.0.editor_lines).then(|| LineChange {
            before: self.document.0.text[1].rope.line_of_offset(range.start)
                ..(self.document.0.text[1].rope.line_of_offset(range.end) + 1)
                    .min(self.document.line_count(1)),
            after_end: if edited.is_empty() {
                0
            } else {
                edited.line_of_offset(range.start + replacement.len()) + 1
            },
        });
        let document = if target == 1 && self.document.0.editor_lines {
            self.document.apply_editor_edit(edited, change)
        } else {
            text[target] = SourceText::from_rope(edited);
            DiffDocument::compare(text, self.document.0.editor_lines)
        };
        DiffReviewResult {
            request: self,
            document,
            range,
            replacement,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Common {
        old: usize,
        new: usize,
    },
    Change {
        old: Option<usize>,
        new: Option<usize>,
        counterpart: Option<usize>,
    },
    Gap {
        hunk: usize,
        count: usize,
    },
    MissingNewline {
        old: bool,
        new: bool,
    },
    EditorEmpty,
    Uncompared {
        index: usize,
        old: Option<usize>,
        new: Option<usize>,
    },
}

impl Row {
    fn key(self) -> u64 {
        match self {
            Self::Common { old, .. } => (old as u64) << 3,
            Self::Change { old: Some(old), .. } => (old as u64) << 3 | 1,
            Self::Change {
                old: None,
                new: Some(new),
                ..
            } => (new as u64) << 3 | 2,
            Self::Gap { hunk, .. } => (hunk as u64) << 3 | 3,
            Self::MissingNewline { old, .. } => 4 + u64::from(!old),
            Self::EditorEmpty => 6,
            Self::Uncompared { index, .. } => (index as u64) << 3 | 7,
            Self::Change {
                old: None,
                new: None,
                ..
            } => unreachable!("a change has at least one side"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Expansion {
    top: usize,
    bottom: usize,
}

#[derive(Clone)]
struct LiveDocument {
    editor: CodeEditorState,
    revision: u64,
    inline: Option<(Option<&'static str>, EditorProjection)>,
    comparisons: ComparisonService,
    pending: Option<PendingComparison>,
}

impl std::fmt::Debug for LiveDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveDocument")
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

impl PartialEq for LiveDocument {
    fn eq(&self, other: &Self) -> bool {
        self.revision == other.revision
            && self.inline == other.inline
            && Arc::ptr_eq(&self.editor.0, &other.editor.0)
            && match (&self.pending, &other.pending) {
                (Some(left), Some(right)) => left.same_job(right),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Eq for LiveDocument {}

impl LiveDocument {
    fn refresh(&mut self, displayed: &DiffDocument) -> Option<DiffDocument> {
        let completed = self
            .pending
            .as_ref()
            .and_then(|job| job.result().map(|result| (job.revision, result)));
        if let Some((revision, compared)) = completed {
            self.pending = None;
            self.revision = revision;
            return Some(self.update_from(&compared).unwrap_or(compared));
        }
        self.update_from(displayed)
    }

    fn update_from(&mut self, previous: &DiffDocument) -> Option<DiffDocument> {
        let snapshot = self.editor.snapshot_since(Some(self.revision))?;
        self.revision = snapshot.revision;
        let text = [
            previous.0.text[0].clone(),
            SourceText::from_rope(snapshot.text),
        ];
        if self.pending.is_some() {
            return Some(DiffDocument::uncompared(text));
        }
        if let Some(document) = previous.try_editor_edit(&text, snapshot.change) {
            return Some(document);
        }
        let (document, pending) = self.comparisons.compare(text, self.revision);
        self.pending = pending;
        Some(document)
    }
}

/// User options and retained context expansion for a diff viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffState {
    pub layout: DiffLayout,
    pub inline: DiffInline,
    pub indicators: DiffIndicators,
    pub context_lines: usize,
    pub expansion_lines: usize,
    pub expand_unchanged: bool,
    pub line_numbers: bool,
    pub wrap: bool,
    pub hunk_actions: bool,
    pub line_selection: bool,
    document: DiffDocument,
    live: Option<LiveDocument>,
    expanded: BTreeMap<usize, Expansion>,
    rows: Vec<Row>,
    hunk_rows: Vec<Range<usize>>,
    active_hunk: Option<usize>,
    reveal_hunk: bool,
    selected_lines: Option<DiffLineRange>,
    selection_anchor: usize,
    line_drag: Option<LineDrag>,
    last_drag_scroll: Option<std::time::Duration>,
    prepared: Option<(DiffLayout, usize, bool)>,
    row_generation: u64,
    horizontal: [Sideways; 2],
}

impl DiffState {
    pub fn new(document: DiffDocument) -> Self {
        let active_hunk = (!document.hunks().is_empty()).then_some(0);
        Self {
            layout: DiffLayout::Split,
            inline: DiffInline::WordAlt,
            indicators: DiffIndicators::Bars,
            context_lines: 3,
            expansion_lines: 100,
            expand_unchanged: false,
            line_numbers: true,
            wrap: false,
            hunk_actions: false,
            line_selection: false,
            document,
            live: None,
            expanded: BTreeMap::new(),
            rows: Vec::new(),
            hunk_rows: Vec::new(),
            active_hunk,
            reveal_hunk: false,
            selected_lines: None,
            selection_anchor: 0,
            line_drag: None,
            last_drag_scroll: None,
            prepared: None,
            row_generation: 0,
            horizontal: [Sideways::default(); 2],
        }
    }

    /// Compare a baseline with a live code editor's shared document.
    ///
    /// The viewer reads edits and undo from the same handle. Review reverts
    /// write an undoable edit back to that handle.
    pub fn from_editor(old: impl Into<Arc<str>>, editor: CodeEditorState) -> Self {
        Self::from_editor_with_service(old.into(), editor, ComparisonService::default())
    }

    fn from_editor_with_service(
        old: Arc<str>,
        editor: CodeEditorState,
        comparisons: ComparisonService,
    ) -> Self {
        let snapshot = editor
            .snapshot_since(None)
            .expect("initial editor snapshot");
        let revision = snapshot.revision;
        let (document, pending) = comparisons.compare(
            [
                SourceText::from_text(old),
                SourceText::from_rope(snapshot.text),
            ],
            revision,
        );
        let mut state = Self::new(document);
        state.live = Some(LiveDocument {
            editor,
            revision,
            inline: None,
            comparisons,
            pending,
        });
        state
    }

    /// Host the returned editor with `SurfaceSource` using the same unique slot key.
    /// The new-side source rows become the editor's visible lines.
    pub fn inline_editor(&mut self, slot: &'static str) -> Option<CodeEditor> {
        self.attach_inline_editor(Some(slot))
            .map(|(editor, _)| editor)
    }

    fn attach_inline_editor(
        &mut self,
        legacy_slot: Option<&'static str>,
    ) -> Option<(CodeEditor, EditorProjection)> {
        let live = self.live.as_mut()?;
        let projection = EditorProjection::default();
        live.inline = Some((legacy_slot, projection.clone()));
        self.prepared = None;
        let editor = CodeEditor::projected(
            live.editor.clone(),
            projection.clone(),
            live.comparisons.clone(),
        );
        Some((editor, projection))
    }

    /// Whether a background full comparison is pending. While this is true,
    /// the current source documents are available and hunks are empty.
    pub fn comparing(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|live| live.pending.is_some())
    }

    /// Apply edits and any completed comparison to the latest editor revision.
    ///
    /// The view does this before laying out the comparison. Use this method
    /// when inspecting the comparison outside a declaration.
    pub fn refresh_document(&mut self) -> bool {
        let Some(live) = &mut self.live else {
            return false;
        };
        let was_comparing = live.pending.is_some();
        let Some(document) = live.refresh(&self.document) else {
            return false;
        };
        if was_comparing
            && live.pending.is_none()
            && let Some((_, projection)) = &live.inline
        {
            let number = live.editor.caret_line();
            let mut projection = projection.0.lock().unwrap();
            if projection.focused {
                projection.reveal.get_or_insert(projection::RevealCaret {
                    number,
                    region: None,
                });
            }
        }
        let hunks = document.hunks();
        if self.document.hunks() != hunks {
            let previous = self.document.hunks();
            let old_len = self.document.line_count(0);
            self.expanded = std::mem::take(&mut self.expanded)
                .into_iter()
                .filter_map(|(index, expansion)| {
                    let before = old_gap(previous, index, old_len);
                    let next_index = hunks.partition_point(|hunk| hunk.old.start < before.end);
                    (before == old_gap(hunks, next_index, old_len))
                        .then_some((next_index, expansion))
                })
                .collect();
            self.active_hunk = hunks
                .len()
                .checked_sub(1)
                .map(|last| self.active_hunk.unwrap_or(0).min(last));
        }
        self.document = document;
        for pane in &mut self.horizontal {
            pane.content = 0.;
        }
        self.prepared = None;
        self.set_selected_lines(
            self.selected_lines
                .filter(|range| range.side == DiffSide::Old),
        );
        true
    }

    /// Replace the comparison with a fixed snapshot.
    pub fn set_document(&mut self, document: DiffDocument) {
        self.live = None;
        self.replace_document(document);
    }

    fn replace_document(&mut self, document: DiffDocument) {
        if !Arc::ptr_eq(&self.document.0, &document.0) {
            self.document = document;
            self.horizontal = [Sideways::default(); 2];
            self.active_hunk = (!self.document.hunks().is_empty()).then_some(0);
            self.reveal_hunk = false;
            self.set_selected_lines(None);
            self.expanded.clear();
            self.prepared = None;
        }
    }

    pub fn document(&self) -> &DiffDocument {
        &self.document
    }

    pub fn active_hunk(&self) -> Option<usize> {
        self.active_hunk
    }

    /// The current horizontal offset of the pane containing this side.
    pub fn horizontal_offset(&self, side: DiffSide) -> f32 {
        if self.wrap {
            0.
        } else {
            self.horizontal[self.pane(usize::from(side == DiffSide::New))].offset
        }
    }

    fn pane(&self, side: usize) -> usize {
        if self.layout == DiffLayout::Unified {
            1
        } else {
            side
        }
    }

    fn horizontal_pan(&mut self, side: usize, delta: f32) {
        let desired =
            (self.horizontal[side].offset + delta).clamp(0., self.horizontal[side].limit());
        for pane in &mut self.horizontal {
            pane.scroll_to(desired);
        }
    }

    fn update_horizontal_measurements(&mut self, measured: [Sideways; 2]) -> bool {
        let mut moved = false;
        for (pane, observation) in self.horizontal.iter_mut().zip(measured) {
            if observation.viewport > 0. {
                let had_scroll = pane.limit() > 0.;
                pane.viewport = observation.viewport;
                pane.content = pane.content.max(observation.content);
                let previous = pane.offset;
                pane.scroll_to(previous);
                moved |= previous != pane.offset || had_scroll != (pane.limit() > 0.);
            }
        }
        moved
    }

    pub fn selected_lines(&self) -> Option<DiffLineRange> {
        self.selected_lines
    }

    /// Select a source range or clear the current selection.
    pub fn set_selected_lines(&mut self, range: Option<DiffLineRange>) {
        self.selected_lines = range.and_then(|range| {
            let side = usize::from(range.side == DiffSide::New);
            let len = self.document.line_count(side);
            let start = range.start.min(range.end);
            (start < len).then(|| DiffLineRange {
                start,
                end: range.start.max(range.end).min(len - 1),
                ..range
            })
        });
        self.selection_anchor = self.selected_lines.map_or(0, |range| range.start);
        self.line_drag = None;
        self.last_drag_scroll = None;
    }

    pub fn dragging_lines(&self) -> bool {
        self.line_drag.is_some() && self.selected_lines.is_some()
    }

    fn select_line(&mut self, side: DiffSide, line: usize, extend: bool) {
        let single = DiffLineRange {
            side,
            start: line,
            end: line,
        };
        match self.selected_lines {
            Some(range) if extend && range.side == side => {
                let (anchor, range) = if line < range.start {
                    (
                        range.end,
                        DiffLineRange {
                            start: line,
                            ..range
                        },
                    )
                } else {
                    (range.start, DiffLineRange { end: line, ..range })
                };
                self.selection_anchor = anchor;
                self.selected_lines = Some(range);
            }
            Some(range) if range == single => self.selected_lines = None,
            _ => {
                self.selected_lines = Some(single);
                self.selection_anchor = line;
            }
        }
    }

    fn extend_line_drag(&mut self, line: usize) {
        if let Some(range) = &mut self.selected_lines {
            range.start = line.min(self.selection_anchor);
            range.end = line.max(self.selection_anchor);
        }
    }

    /// Select the block and request that it be centered on the next frame.
    pub fn go_to_hunk(&mut self, index: usize) -> bool {
        if index >= self.document.hunks().len() {
            return false;
        }
        self.active_hunk = Some(index);
        self.reveal_hunk = true;
        true
    }

    pub fn review_request(
        &self,
        index: usize,
        action: DiffReviewAction,
    ) -> Option<DiffReviewRequest> {
        self.document.hunks().get(index)?;
        Some(DiffReviewRequest {
            document: self.document.clone(),
            hunk_index: index,
            action,
            editor_ending: self.live.as_ref().map(|live| live.editor.line_ending()),
        })
    }

    /// Install an asynchronous resolution only if its original comparison is still displayed.
    pub fn finish_review(&mut self, resolved: DiffReviewResult) -> bool {
        if !Arc::ptr_eq(&self.document.0, &resolved.request.document.0) {
            return false;
        }
        if let Some(live) = &mut self.live {
            let revision = if resolved.request.action == DiffReviewAction::Revert {
                live.editor.replace_at_revision(
                    live.revision,
                    resolved.range,
                    &resolved.replacement,
                )
            } else {
                (live.editor.revision() == live.revision).then_some(live.revision)
            };
            let Some(revision) = revision else {
                return false;
            };
            live.revision = revision;
        }
        self.replace_document(resolved.document);
        if let Some(last) = self.document.hunks().len().checked_sub(1) {
            self.go_to_hunk(resolved.request.hunk_index.min(last));
        }
        true
    }

    fn expand_gap(&mut self, hunk: usize, direction: Expand) {
        let entry = self.expanded.entry(hunk).or_default();
        let step = self.expansion_lines.max(1);
        match direction {
            Expand::Before => entry.bottom = entry.bottom.saturating_add(step),
            Expand::After => entry.top = entry.top.saturating_add(step),
            Expand::All => entry.top = usize::MAX,
        }
        self.prepared = None;
    }

    fn prepare(&mut self) {
        let options = (self.layout, self.context_lines, self.expand_unchanged);
        if self
            .prepared
            .is_some_and(|(layout, _, _)| layout != self.layout)
        {
            for pane in &mut self.horizontal {
                pane.content = 0.;
                pane.bar_offset = 0.;
                pane.bar_observed = 0.;
            }
        }
        if self.prepared == Some(options) {
            return;
        }
        self.line_drag = None;
        self.last_drag_scroll = None;
        self.prepared = Some(options);
        self.row_generation = self.row_generation.wrapping_add(2);
        self.rows.clear();
        self.hunk_rows.clear();
        if self.comparing() {
            return;
        }
        let lengths = [self.document.line_count(0), self.document.line_count(1)];
        let document = self.document.clone();
        let hunks = document.hunks();
        let mut start = [0, 0];
        for index in 0..=hunks.len() {
            let hunk = hunks.get(index);
            let end = hunk.map_or(lengths, |hunk| [hunk.old.start, hunk.new.start]);
            let count = end[0] - start[0];
            let expansion = self.expanded.get(&index).copied().unwrap_or_default();
            let before = if index == 0 { 0 } else { self.context_lines };
            let after = if hunk.is_none() {
                0
            } else {
                self.context_lines
            };
            let top = before.saturating_add(expansion.top).min(count);
            let bottom = after.saturating_add(expansion.bottom).min(count - top);
            let hidden = count - top - bottom;
            let common = |line| Row::Common {
                old: start[0] + line,
                new: start[1] + line,
            };
            if hidden <= 1 || self.expand_unchanged || hunks.is_empty() {
                self.rows.extend((0..count).map(common));
            } else {
                self.rows.extend((0..top).map(common));
                self.rows.push(Row::Gap {
                    hunk: index,
                    count: hidden,
                });
                self.rows.extend((count - bottom..count).map(common));
            }
            if let Some(hunk) = hunk {
                let row_start = self.rows.len();
                self.push_change(hunk);
                self.hunk_rows.push(row_start..self.rows.len());
                start = [hunk.old.end, hunk.new.end];
            }
        }
        if self.has_empty_editor_row() {
            self.rows.push(Row::EditorEmpty);
        }
    }

    fn has_empty_editor_row(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.inline.is_some())
            && self.document.line_count(1) == 0
    }

    fn uncompared_length(&self) -> usize {
        let new = self.document.line_count(1);
        if self.layout == DiffLayout::Split {
            new.max(self.document.line_count(0))
        } else {
            new
        }
    }

    fn row_count(&self) -> usize {
        if self.comparing() {
            self.uncompared_length() + usize::from(self.has_empty_editor_row())
        } else {
            self.rows.len()
        }
    }

    fn row(&self, index: usize) -> Row {
        if !self.comparing() {
            return self.rows[index];
        }
        let old = (self.layout == DiffLayout::Split && index < self.document.line_count(0))
            .then_some(index);
        let new = (index < self.document.line_count(1)).then_some(index);
        if old.is_none() && new.is_none() {
            Row::EditorEmpty
        } else {
            Row::Uncompared { index, old, new }
        }
    }

    fn push_change(&mut self, hunk: &DiffHunk) {
        let old_count = hunk.old.len();
        let new_count = hunk.new.len();
        let [old_pad, new_pad] = alignment(&self.document, hunk);
        let old_on = |row: usize| {
            row.checked_sub(old_pad)
                .filter(|&line| line < old_count)
                .map(|line| hunk.old.start + line)
        };
        let new_on = |row: usize| {
            row.checked_sub(new_pad)
                .filter(|&line| line < new_count)
                .map(|line| hunk.new.start + line)
        };
        let old_end = hunk.old.end > 0
            && !self.document.0.editor_lines
            && hunk.old.end == self.document.line_count(0)
            && !hunk.old.is_empty()
            && !self.document.0.text[0].ends_with_newline();
        let new_end = hunk.new.end > 0
            && !self.document.0.editor_lines
            && hunk.new.end == self.document.line_count(1)
            && !hunk.new.is_empty()
            && !self.document.0.text[1].ends_with_newline();
        if self.layout == DiffLayout::Split {
            self.rows
                .extend((0..old_count.max(new_count)).map(|offset| Row::Change {
                    old: old_on(offset),
                    new: new_on(offset),
                    counterpart: None,
                }));
            if old_end || new_end {
                self.rows.push(Row::MissingNewline {
                    old: old_end,
                    new: new_end,
                });
            }
        } else {
            self.rows.extend(
                hunk.old
                    .clone()
                    .enumerate()
                    .map(|(offset, old)| Row::Change {
                        old: Some(old),
                        new: None,
                        counterpart: new_on(old_pad + offset),
                    }),
            );
            if old_end {
                self.rows.push(Row::MissingNewline {
                    old: true,
                    new: false,
                });
            }
            self.rows.extend(
                hunk.new
                    .clone()
                    .enumerate()
                    .map(|(offset, new)| Row::Change {
                        old: None,
                        new: Some(new),
                        counterpart: old_on(new_pad + offset),
                    }),
            );
            if new_end {
                self.rows.push(Row::MissingNewline {
                    old: false,
                    new: true,
                });
            }
        }
    }

    fn reveal_editor_line(&mut self, line: usize) -> Option<usize> {
        if self.comparing() {
            return if line == 0 && self.has_empty_editor_row() {
                Some(self.uncompared_length())
            } else {
                (line < self.document.line_count(1)).then_some(line)
            };
        }
        let matches_line = |row: &Row| match *row {
            Row::Common { new, .. } | Row::Change { new: Some(new), .. } => new == line,
            Row::EditorEmpty => line == 0,
            _ => false,
        };
        if let Some(row) = self.rows.iter().position(matches_line) {
            return Some(row);
        }
        let hunks = self.document.hunks();
        let hunk = hunks.partition_point(|hunk| hunk.new.end <= line);
        if !self
            .rows
            .iter()
            .any(|row| matches!(row, Row::Gap { hunk: gap, .. } if *gap == hunk))
        {
            return None;
        }
        let start = hunk.checked_sub(1).map_or(0, |index| hunks[index].new.end);
        let end = hunks
            .get(hunk)
            .map_or(self.document.line_count(1), |entry| entry.new.start);
        if !(start..end).contains(&line) {
            return None;
        }
        let expansion = self.expanded.entry(hunk).or_default();
        if line - start < end - line && hunk != 0 {
            expansion.top = expansion
                .top
                .max(line + 1 - start - self.context_lines.min(line + 1 - start));
        } else if hunk < hunks.len() {
            expansion.bottom = expansion
                .bottom
                .max((end - line).saturating_sub(self.context_lines));
        } else {
            expansion.top = expansion
                .top
                .max((line + 1 - start).saturating_sub(self.context_lines));
        }
        self.prepared = None;
        self.prepare();
        self.rows.iter().position(matches_line)
    }
}

fn old_gap(hunks: &[DiffHunk], index: usize, old_len: usize) -> Range<usize> {
    let start = index
        .checked_sub(1)
        .map_or(0, |previous| hunks[previous].old.end);
    let end = hunks.get(index).map_or(old_len, |next| next.old.start);
    start..end
}

impl Default for DiffState {
    fn default() -> Self {
        Self::new(DiffDocument::new("", ""))
    }
}

/// The range mounted into the retained view, including overscan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffViewResponse {
    pub rendered: Range<usize>,
    pub row_count: usize,
    pub review: Option<DiffReviewRequest>,
    /// Whether the user's line selection changed in this declaration.
    pub selection_changed: bool,
}

#[derive(Clone, Copy)]
enum Expand {
    Before,
    After,
    All,
}

/// Show a bounded diff viewport. Use the same state for split and unified view.
#[component]
pub fn diff_view(cx: &mut UiContext<'_>, state: &mut DiffState, height: f32) -> DiffViewResponse {
    diff_view_with_annotations(cx, state, height, &[], |_, _| {})
}

/// Show a diff viewport with application-owned content under source lines.
/// Only annotations on mounted, expanded lines are declared.
#[component]
pub fn diff_view_with_annotations(
    cx: &mut UiContext<'_>,
    state: &mut DiffState,
    height: f32,
    annotations: &[DiffAnnotation],
    mut render_annotation: impl FnMut(&mut UiContext<'_>, &DiffAnnotation),
) -> DiffViewResponse {
    state.refresh_document();
    if let Some(live) = &state.live
        && live.pending.is_some()
    {
        let delay = if live.comparisons.has_wake_callback() {
            100
        } else {
            32
        };
        cx.request_rebuild_at(cx.now() + std::time::Duration::from_millis(delay));
    }
    state.prepare();
    let inline = state.live.as_ref().and_then(|live| live.inline.clone());
    let editor_scroll = inline
        .as_ref()
        .and_then(|(_, projection)| projection.0.lock().unwrap().horizontal_request.take());
    let caret = inline
        .as_ref()
        .and_then(|(_, projection)| projection.0.lock().unwrap().reveal.take());
    let caret = caret.and_then(|target| {
        state
            .reveal_editor_line(target.number)
            .map(|row| (row, target.region))
    });
    let annotations = Annotations::new(annotations);
    let mut expanded = None;
    let mut review = None;
    let mut line_input = LineInput::default();
    let previous_selection = state.selected_lines;
    if !state.line_selection || !state.line_numbers {
        state.line_drag = None;
        state.last_drag_scroll = None;
    }
    let row_count = state.row_count();
    let has_bars = !state.wrap
        && (state.horizontal[1].limit() > 0.
            || state.layout == DiffLayout::Split && state.horizontal[0].limit() > 0.);
    let bar_height = if has_bars {
        12_f32.min(height * 0.5)
    } else {
        0.
    };
    let viewport_height = height - bar_height;
    let mut bar_pan = None;
    let response = column(cx)
        .width_percent(100.)
        .font_family(FontFamily::Monospace)
        .aria_label("Diff viewer")
        .children(|cx| {
            if state.hunk_actions {
                review = review_controls(cx, state);
            } else if state.comparing() {
                text(cx, "Comparing…").color(Color::Muted);
            }
            let reveal = std::mem::take(&mut state.reveal_hunk)
                .then_some(state.active_hunk)
                .flatten()
                .and_then(|index| state.hunk_rows.get(index))
                .map(|rows| rows.start);
            let active_rows = state
                .active_hunk
                .filter(|_| state.hunk_actions)
                .and_then(|index| state.hunk_rows.get(index))
                .cloned();
            let response = column(cx)
                .width_percent(100.)
                .children(|cx| {
                    let scroll = selection_scroll(cx, state, &mut line_input);
                    if inline.is_some() {
                        line_input.editor_clip = cx.presentation_bounds();
                    }
                    if has_bars && let Some([left, _, right, _]) = cx.presentation_bounds() {
                        let rail = if state.hunk_actions { 2. } else { 0. };
                        let divider = (left + right + rail) * 0.5;
                        for (x, delta) in cx.horizontal_pan() {
                            let side = state.pane(usize::from(x >= divider));
                            state.horizontal_pan(side, delta);
                        }
                    }
                    let list = variable_virtual_list(cx, row_count, 22.)
                        .height(viewport_height)
                        .width_percent(100.)
                        .reveal_centered(reveal)
                        .keep_row(state.line_drag.map(|drag| drag.row))
                        .scroll_by(scroll);
                    let list = match (&caret, reveal) {
                        (Some((row, Some(region))), None) => {
                            list.reveal_region(*row, region.clone())
                        }
                        (Some((row, None)), None) => list.reveal(Some(*row)),
                        _ => list,
                    };
                    let response = list.rows(
                        |index| state.row(index).key(),
                        |cx, index| match state.row(index) {
                            Row::Gap { hunk, count } => {
                                let first = hunk == 0;
                                let last = hunk == state.document.hunks().len();
                                let step = state.expansion_lines.max(1);
                                let change = gap(cx, count, first, last, step);
                                if let Some(direction) = change {
                                    expanded = Some((hunk, direction));
                                }
                            }
                            row => {
                                let active = active_rows
                                    .as_ref()
                                    .is_some_and(|rows| rows.contains(&index));
                                line_input.row = index;
                                diff_row(cx, state, row, active, &mut line_input);
                                let notes = annotations.at(row);
                                if notes.iter().any(|side| !side.is_empty()) {
                                    annotation_row(
                                        cx,
                                        state,
                                        active,
                                        notes,
                                        &mut render_annotation,
                                    );
                                }
                            }
                        },
                    );
                    if let Some((Some(slot), _)) = &inline {
                        column(cx)
                            .key(*slot)
                            .absolute(0., 0.)
                            .width_percent(100.)
                            .height(viewport_height)
                            .end();
                    }
                    response
                })
                .inner;
            if has_bars {
                bar_pan = horizontal_bars(cx, state, bar_height);
            }
            response
        })
        .inner;
    if let Some((_, projection)) = inline {
        projection.0.lock().unwrap().lines = line_input.editor_lines;
    }
    if !state.wrap {
        let mut moved = state.update_horizontal_measurements(line_input.sideways_measurements);
        if let Some(offset) = editor_scroll {
            let pane = &mut state.horizontal[1];
            let previous = pane.offset;
            pane.scroll_to(offset);
            moved |= pane.offset != previous;
        }
        if let Some((side, offset)) = bar_pan {
            let delta = offset - state.horizontal[side].offset;
            state.horizontal_pan(side, delta);
            moved = true;
        }
        if moved {
            cx.request_rebuild();
        }
    }
    if let Some((hunk, direction)) = expanded {
        state.expand_gap(hunk, direction);
    }
    if let Some((drag, line, extend)) = line_input.press {
        state.select_line(drag.side, line, extend);
        if line_input.held {
            state.line_drag = Some(drag);
        }
    } else if line_input.held {
        if let Some(line) = line_input.reached {
            state.extend_line_drag(line);
        }
    } else {
        state.line_drag = None;
        state.last_drag_scroll = None;
    }
    let selection_changed = previous_selection != state.selected_lines;
    if selection_changed {
        cx.request_rebuild();
    }
    DiffViewResponse {
        rendered: response.rendered,
        row_count,
        review,
        selection_changed,
    }
}

#[component]
fn horizontal_bars(
    cx: &mut UiContext<'_>,
    state: &mut DiffState,
    height: f32,
) -> Option<(usize, f32)> {
    let padding = gutter_width(state) + indicator_width(state) + 8.;
    row(cx)
        .width_percent(100.)
        .height(height)
        .shrink(0.)
        .children(|cx| {
            if state.hunk_actions {
                column(cx).width(2.).shrink(0.).end();
            }
            let mut moved = None;
            if state.layout == DiffLayout::Split {
                moved = horizontal_bar(cx, &mut state.horizontal[0], padding, height)
                    .map(|offset| (0, offset));
                column(cx)
                    .width(1.)
                    .shrink(0.)
                    .background(Color::Border)
                    .end();
            }
            horizontal_bar(cx, &mut state.horizontal[1], padding, height)
                .map(|offset| (1, offset))
                .or(moved)
        })
        .inner
}

#[component]
fn horizontal_bar(
    cx: &mut UiContext<'_>,
    pane: &mut Sideways,
    padding: f32,
    height: f32,
) -> Option<f32> {
    const SCROLL_ROUNDING: f32 = 0.5;
    row(cx)
        .width(0.)
        .grow(1.)
        .min_width(0.)
        .height(height)
        .padding_left(padding)
        .padding_right(8.)
        .background(Color::Surface)
        .children(|cx| {
            if pane.limit() <= 0. {
                return None;
            }
            row(cx)
                .width_percent(100.)
                .height(height)
                .scroll_x(true)
                .children(|cx| {
                    let observation = cx.inline_scroll_viewport().and_then(|[offset, _]| {
                        let offset = offset.clamp(0., pane.limit());
                        if (offset - pane.bar_observed).abs() > SCROLL_ROUNDING {
                            pane.bar_observed = offset;
                            Some(offset)
                        } else {
                            None
                        }
                    });
                    let moved = if (pane.offset - pane.bar_offset).abs() > SCROLL_ROUNDING {
                        cx.scroll_to_x(pane.offset);
                        pane.bar_offset = pane.offset;
                        None
                    } else {
                        observation.and_then(|offset| {
                            if (offset - pane.bar_offset).abs() > SCROLL_ROUNDING {
                                pane.bar_offset = offset;
                                Some(offset)
                            } else {
                                None
                            }
                        })
                    };
                    column(cx)
                        .width(pane.content + projection::SIDEWAYS_END_PADDING)
                        .shrink(0.)
                        .height(height)
                        .end();
                    moved
                })
                .inner
        })
        .inner
}

fn selection_scroll(cx: &mut UiContext<'_>, state: &mut DiffState, input: &mut LineInput) -> f32 {
    if !state.dragging_lines() {
        return 0.;
    }
    let Some((_, y)) = cx.pointer_position() else {
        return 0.;
    };
    let Some([_, top, _, bottom]) = cx.presentation_bounds() else {
        return 0.;
    };
    let bottom = bottom.min(cx.viewport_size()[1]);
    let top = top.max(0.);
    if bottom <= top {
        return 0.;
    }
    let y = y as f32;
    let clamped = y.clamp(top, (bottom - 0.01).max(top));
    input.pointer_y = Some(clamped);
    let past = y - y.clamp(top, bottom);
    let now = cx.now();
    let elapsed = state
        .last_drag_scroll
        .replace(now)
        .map_or(0., |then| now.saturating_sub(then).as_secs_f32());
    if past == 0. {
        return 0.;
    }
    cx.request_animation_frame();
    past.clamp(-300., 300.) * 15. * elapsed.min(0.05)
}

#[component]
fn annotation_row(
    cx: &mut UiContext<'_>,
    state: &DiffState,
    active: bool,
    [old, new]: [&[(usize, &DiffAnnotation)]; 2],
    render: &mut impl FnMut(&mut UiContext<'_>, &DiffAnnotation),
) {
    row(cx)
        .width_percent(100.)
        .align(Align::Stretch)
        .children(|cx| {
            review_rail(cx, state, active);
            if state.layout == DiffLayout::Split {
                annotation_column(
                    cx,
                    state,
                    old.iter().map(|(_, annotation)| *annotation),
                    render,
                );
                column(cx)
                    .width(1.)
                    .shrink(0.)
                    .background(Color::Border)
                    .end();
                annotation_column(
                    cx,
                    state,
                    new.iter().map(|(_, annotation)| *annotation),
                    render,
                );
            } else if old.is_empty() || new.is_empty() {
                annotation_column(
                    cx,
                    state,
                    old.iter().chain(new).map(|(_, annotation)| *annotation),
                    render,
                );
            } else {
                // Both notes refer to the same unchanged line in unified view.
                let mut notes = old.iter().chain(new).copied().collect::<Vec<_>>();
                notes.sort_unstable_by_key(|(order, _)| *order);
                annotation_column(
                    cx,
                    state,
                    notes.into_iter().map(|(_, annotation)| annotation),
                    render,
                );
            }
        });
}

#[component]
fn annotation_column<'a>(
    cx: &mut UiContext<'_>,
    state: &DiffState,
    notes: impl Iterator<Item = &'a DiffAnnotation>,
    render: &mut impl FnMut(&mut UiContext<'_>, &DiffAnnotation),
) {
    column(cx)
        .width(0.)
        .min_width(0.)
        .grow(1.)
        .clip(true)
        .background(Color::Surface)
        .children(|cx| {
            column(cx)
                .width_percent(100.)
                .padding_left(gutter_width(state) + indicator_width(state) + 8.)
                .padding_right(8.)
                .children(|cx| {
                    for note in notes {
                        let side = u64::from(note.side == DiffSide::New);
                        cx.keyed(side, |cx| cx.keyed(note.key, |cx| render(cx, note)));
                    }
                });
        });
}

#[component]
fn review_rail(cx: &mut UiContext<'_>, state: &DiffState, active: bool) {
    if state.hunk_actions {
        column(cx)
            .width(2.)
            .shrink(0.)
            .background(if active {
                Color::Accent
            } else {
                Color::Surface
            })
            .end();
    }
}

fn gutter_width(state: &DiffState) -> f32 {
    if !state.line_numbers {
        return 0.;
    }
    let max = state
        .document
        .line_count(0)
        .max(state.document.line_count(1));
    ((max.max(1).ilog10() + 1).max(3) * 9 + 12) as f32
}

fn indicator_width(state: &DiffState) -> f32 {
    match state.indicators {
        DiffIndicators::Bars => 3.,
        DiffIndicators::Signs => 14.,
        DiffIndicators::None => 0.,
    }
}

#[component]
fn review_controls(cx: &mut UiContext<'_>, state: &mut DiffState) -> Option<DiffReviewRequest> {
    row(cx)
        .width_percent(100.)
        .align(Align::Center)
        .wrap(true)
        .padding(6)
        .gap(6)
        .background(Color::Panel)
        .children(|cx| {
            let count = state.document.hunks().len();
            let mut active = state.active_hunk();
            let previous = active.and_then(|i| i.checked_sub(1));
            let next = active.map(|i| i + 1).filter(|&i| i < count);
            if button(cx)
                .ghost()
                .text("Previous change")
                .disabled(previous.is_none())
                .clicked()
                && let Some(previous) = previous
            {
                state.go_to_hunk(previous);
                active = Some(previous);
            }
            if button(cx)
                .ghost()
                .text("Next change")
                .disabled(next.is_none())
                .clicked()
                && let Some(next) = next
            {
                state.go_to_hunk(next);
                active = Some(next);
            }
            if let Some(active) = active {
                text!(cx, "{} of {}", active + 1, count).color(Color::Muted);
            } else {
                text(
                    cx,
                    if state.comparing() {
                        "Comparing…"
                    } else {
                        "No changes"
                    },
                )
                .color(Color::Muted);
            }
            column(cx).grow(1.).end();
            let keep = button(cx).text("Keep").disabled(active.is_none()).clicked();
            let revert = button(cx)
                .text("Revert")
                .disabled(active.is_none())
                .clicked();
            active.and_then(|index| {
                if keep {
                    state.review_request(index, DiffReviewAction::Keep)
                } else if revert {
                    state.review_request(index, DiffReviewAction::Revert)
                } else {
                    None
                }
            })
        })
        .inner
}

#[component]
fn gap(
    cx: &mut UiContext<'_>,
    count: usize,
    first: bool,
    last: bool,
    step: usize,
) -> Option<Expand> {
    row(cx)
        .width_percent(100.)
        .height(32.)
        .align(Align::Center)
        .padding_x(6)
        .gap(4)
        .background(Color::Control)
        .children(|cx| {
            let mut expand = None;
            if count > step {
                if !first
                    && button(cx)
                        .ghost()
                        .text("↓")
                        .aria_label("Expand down")
                        .clicked()
                {
                    expand = Some(Expand::After);
                }
                if !last
                    && button(cx)
                        .ghost()
                        .text("↑")
                        .aria_label("Expand up")
                        .clicked()
                {
                    expand = Some(Expand::Before);
                }
            }
            if button(cx)
                .ghost()
                .text(format!("{count} unchanged lines"))
                .clicked()
            {
                expand = Some(Expand::All);
            }
            expand
        })
        .inner
}

#[derive(Clone, Copy)]
enum Line<'a> {
    Source(usize, Option<usize>),
    Fill,
    Message(&'a str),
}

fn source_cells(entry: Row) -> (Line<'static>, Line<'static>, bool) {
    const END: &str = "No newline at end of file";
    match entry {
        Row::Common { old, new } => (Line::Source(old, None), Line::Source(new, None), false),
        Row::Uncompared { old, new, .. } => (
            old.map_or(Line::Fill, |line| Line::Source(line, None)),
            new.map_or(Line::Fill, |line| Line::Source(line, None)),
            false,
        ),
        Row::Change {
            old,
            new,
            counterpart,
        } => (
            old.map_or(Line::Fill, |line| Line::Source(line, new.or(counterpart))),
            new.map_or(Line::Fill, |line| Line::Source(line, old.or(counterpart))),
            true,
        ),
        Row::MissingNewline { old, new } => (
            if old { Line::Message(END) } else { Line::Fill },
            if new { Line::Message(END) } else { Line::Fill },
            false,
        ),
        Row::EditorEmpty => (Line::Fill, Line::Source(0, None), false),
        Row::Gap { .. } => unreachable!("gaps have their own layout"),
    }
}

#[component]
fn diff_row(
    cx: &mut UiContext<'_>,
    state: &DiffState,
    entry: Row,
    active: bool,
    input: &mut LineInput,
) {
    let (old, new, changed) = source_cells(entry);
    let row = row(cx)
        .width_percent(100.)
        .min_height(22.)
        .align(Align::Stretch);
    let row = if state.wrap { row } else { row.height(22.) };
    row.children(|cx| {
        input.editor_row_top = input
            .editor_clip
            .and_then(|_| cx.presentation_bounds())
            .map(|[_, top, _, _]| top);
        review_rail(cx, state, active);
        if state.layout == DiffLayout::Split {
            line(cx, state, 0, old, changed, input);
            column(cx)
                .width(1.)
                .shrink(0.)
                .background(Color::Border)
                .end();
            line(cx, state, 1, new, changed, input);
        } else if matches!(new, Line::Fill) {
            line(cx, state, 0, old, changed, input);
        } else {
            line(cx, state, 1, new, changed, input);
        }
    });
}

#[component]
fn line(
    cx: &mut UiContext<'_>,
    state: &DiffState,
    side: usize,
    line: Line<'_>,
    changed: bool,
    input: &mut LineInput,
) {
    let theme = cx.theme();
    let accent = if side == 0 {
        Color::Danger
    } else {
        Color::Success
    };
    let tone = if theme.is_dark() { 0.2 } else { 0.12 };
    let bg = if changed {
        theme.blend(Color::Surface, accent, tone)
    } else {
        Color::Surface
    };
    let gutter = if changed {
        theme.blend(Color::Surface, accent, tone * 0.75)
    } else {
        Color::Surface
    };
    let half = row(cx).width(0.).grow(1.).clip(true).align(Align::Center);
    match line {
        Line::Fill => {
            half.background(Color::Panel).end();
        }
        Line::Message(message) => {
            half.background(Color::Surface).children(|cx| {
                row(cx).width_percent(100.).padding_x(10).children(|cx| {
                    text(cx, message)
                        .min_width(0.)
                        .color(Color::Muted)
                        .ellipsis(true);
                });
            });
        }
        Line::Source(index, other) => {
            let source_side = [DiffSide::Old, DiffSide::New][side];
            let selected = state
                .selected_lines
                .is_some_and(|range| range.contains(source_side, index));
            let bg = if selected {
                theme.blend(bg, Color::Accent, 0.18)
            } else {
                bg
            };
            let gutter = if selected {
                theme.blend(gutter, Color::Accent, 0.30)
            } else {
                gutter
            };
            let line = if state.document.line_count(side) == 0 {
                Cow::Borrowed("")
            } else {
                state.document.line(side, index)
            };
            let source = visible_line(&line);
            let spans = other.map_or_else(Vec::new, |other| {
                inline_spans(
                    source,
                    visible_line(&state.document.line(1 - side, other)),
                    state.inline,
                    accent,
                )
            });
            half.background(bg).children(|cx| {
                if let Some(y) = input.pointer_y
                    && state.line_drag.is_some_and(|drag| drag.side == source_side)
                    && cx
                        .presentation_bounds()
                        .is_some_and(|[_, top, _, bottom]| top <= y && y < bottom)
                {
                    input.reached = Some(index);
                }
                if state.line_numbers {
                    let number = if selected {
                        Color::Accent
                    } else {
                        Color::Muted
                    };
                    if state.line_selection {
                        let drag = LineDrag {
                            row: input.row,
                            side: source_side,
                        };
                        let source_label = if side == 0 { "Old" } else { "New" };
                        let label = format!("{source_label} line {}", index + 1);
                        let response = plico::widgets::button_base(cx, label)
                            .pointer_drag_handle()
                            .width(gutter_width(state))
                            .height_percent(100.)
                            .align(Align::Center)
                            .justify(Justify::End)
                            .shrink(0.)
                            .padding_x(6)
                            .background(gutter)
                            .hover_background(gutter)
                            .pressed_background(gutter)
                            .motion(plico::Motion::None)
                            .selected(selected)
                            .children(|cx| {
                                text!(cx, "{}", index + 1).color(number);
                                cx.pointer_press_modifiers()
                            });
                        if let Some(modifiers) = response.inner {
                            input.held = true;
                            if state.line_drag.is_none() {
                                input.press = Some((drag, index, modifiers.shift()));
                            }
                        } else if response.clicked() && state.line_drag != Some(drag) {
                            input.press = Some((drag, index, false));
                        }
                    } else {
                        row(cx)
                            .width(gutter_width(state))
                            .height_percent(100.)
                            .align(Align::Center)
                            .justify(Justify::End)
                            .shrink(0.)
                            .padding_x(6)
                            .background(gutter)
                            .children(|cx| {
                                text!(cx, "{}", index + 1).color(number);
                            });
                    }
                }
                match (changed, state.indicators) {
                    (true, DiffIndicators::Bars) => {
                        column(cx)
                            .height_percent(100.)
                            .width(3.)
                            .shrink(0.)
                            .background(accent)
                            .end();
                    }
                    (true, DiffIndicators::Signs) => {
                        text(cx, if side == 0 { "−" } else { "+" })
                            .width(indicator_width(state))
                            .shrink(0.)
                            .color(accent);
                    }
                    (_, DiffIndicators::None) => {}
                    _ => {
                        column(cx).width(indicator_width(state)).shrink(0.).end();
                    }
                }
                let edit = side == 1
                    && state
                        .live
                        .as_ref()
                        .is_some_and(|live| live.inline.is_some());
                let pane = state.pane(side);
                let horizontal = if state.wrap {
                    0.
                } else {
                    state.horizontal[pane].offset
                };
                row(cx)
                    .width(0.)
                    .grow(1.)
                    .min_width(0.)
                    .min_height(projection::LEADING)
                    .align(Align::Center)
                    .clip(true)
                    .selectable(!edit)
                    .padding_x(8)
                    .children(|cx| {
                        if edit
                            && let Some([left, top, right, bottom]) = cx.presentation_bounds()
                            && let Some([clip_left, clip_top, clip_right, clip_bottom]) =
                                input.editor_clip
                        {
                            let bounds = [
                                left.max(clip_left),
                                top.max(clip_top),
                                right.min(clip_right),
                                bottom.min(clip_bottom),
                            ];
                            if bounds[2] > bounds[0] && bounds[3] > bounds[1] {
                                input.editor_lines.push(VisibleLine {
                                    number: index,
                                    bounds,
                                    origin: [left + 8., top],
                                    size: [(right - left - 16.).max(1.), bottom - top],
                                    row_top: input.editor_row_top.unwrap_or(top),
                                    background: theme.resolve(bg),
                                    foreground: theme.resolve(Color::Foreground),
                                    accent: theme.resolve(Color::Accent),
                                    wrap: state.wrap,
                                    horizontal,
                                });
                            }
                        }
                        if !state.wrap {
                            let measure = &mut input.sideways_measurements[pane];
                            if let Some([width, _]) = cx.layout_size() {
                                measure.viewport = (width - 16.).max(1.);
                            }
                            let mut identity = DefaultHasher::new();
                            source.hash(&mut identity);
                            row(cx)
                                .key(identity.finish())
                                .min_width(0.)
                                .shrink(0.)
                                .motion(plico::Motion::None)
                                .translate(-horizontal, 0.)
                                .children(|cx| {
                                    if let Some([width, _]) = cx.layout_size() {
                                        measure.content = measure.content.max(width);
                                    }
                                    text(cx, source)
                                        .font_size(projection::FONT)
                                        .no_wrap()
                                        .shrink(0.)
                                        .spans(&spans);
                                });
                        } else {
                            text(cx, source)
                                .font_size(projection::FONT)
                                .min_width(0.)
                                .shrink(1.)
                                .spans(&spans);
                        }
                    });
            });
        }
    }
}

// MyGO diffmodel.go pairs unequal replacement runs by a shared prefix and
// suffix score. Cap the search so a large replacement does not turn quadratic.
fn alignment(document: &DiffDocument, hunk: &DiffHunk) -> [usize; 2] {
    let ranges = [&hunk.old, &hunk.new];
    let shorter = usize::from(ranges[0].len() > ranges[1].len());
    let count = ranges[shorter].len();
    let total = ranges[1 - shorter].len();
    if count == 0 || count == total || count.saturating_mul(total - count + 1) > 4096 {
        return [0; 2];
    }
    let normalized = |side: usize| {
        ranges[side]
            .clone()
            .map(|line| {
                document
                    .line(side, line)
                    .split_whitespace()
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
    };
    let short = normalized(shorter);
    let long = normalized(1 - shorter);
    let score = |offset: usize| {
        short
            .iter()
            .zip(&long[offset..])
            .map(|(a, b)| similarity(a, b))
            .sum::<f64>()
    };
    let mut best = 0;
    let mut best_score = score(best);
    for offset in 1..=total - count {
        let candidate = score(offset);
        if candidate > best_score + 0.5 * count as f64 {
            best = offset;
            best_score = candidate;
        }
    }
    let mut padding = [0; 2];
    padding[shorter] = best;
    padding
}

fn similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.;
    }
    let prefix = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
    let suffix = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take(a.len().min(b.len()) - prefix)
        .take_while(|(a, b)| a == b)
        .count();
    (prefix + suffix) as f64 / a.len().max(b.len()) as f64
}

// Keep byte ranges aligned with UTF-8 token boundaries in the glyph spans.
fn tokens(line: &str, inline: DiffInline) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut previous = None;
    for (start, ch) in line.char_indices() {
        let kind = if ch.is_alphanumeric() || ch == '_' {
            1
        } else if ch.is_whitespace() {
            2
        } else {
            0
        };
        let end = start + ch.len_utf8();
        if inline != DiffInline::Character && kind != 0 && previous == Some(kind) {
            ranges.last_mut().unwrap().end = end;
        } else {
            ranges.push(start..end);
        }
        previous = Some(kind);
    }
    ranges
}

fn inline_spans(line: &str, other: &str, inline: DiffInline, color: Color) -> Vec<TextSpan> {
    if inline == DiffInline::None || line == other {
        return Vec::new();
    }
    let left = tokens(line, inline);
    let right = tokens(other, inline);
    let mut input = InternedInput::<&str>::default();
    input.update_before(left.iter().map(|span| &line[span.clone()]));
    input.update_after(right.iter().map(|span| &other[span.clone()]));
    let diff = Diff::compute(Algorithm::Histogram, &input);
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for hunk in diff.hunks() {
        let removed = hunk.before;
        if removed.is_empty() {
            continue;
        }
        let range = left[removed.start as usize].start..left[removed.end as usize - 1].end;
        if let Some(last) = ranges.last_mut()
            && (inline == DiffInline::WordLine
                || inline == DiffInline::WordAlt
                    && line[last.end..range.start].chars().take(2).count() <= 1)
        {
            last.end = range.end;
        } else {
            ranges.push(range);
        }
    }
    ranges
        .into_iter()
        .map(|range| TextSpan {
            range,
            weight: 700,
            italic: false,
            font_size_percent: None,
            strikethrough: false,
            color: Some(color),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_splices_only_the_chosen_side_and_preserves_line_endings() {
        for (before, after) in [
            ("", "été"),
            ("été", ""),
            ("one\r\ntwo\r\n", "one\r\nnew\r\ntwo\r\n"),
            ("one\nlast\n", "one\nlast"),
        ] {
            let mut state = DiffState::new(DiffDocument::new(before, after));
            let keep = state
                .review_request(0, DiffReviewAction::Keep)
                .unwrap()
                .resolve();
            assert_eq!(keep.document().old_text(), after);
            assert_eq!(keep.document().new_text(), after);
            let revert = state
                .review_request(0, DiffReviewAction::Revert)
                .unwrap()
                .resolve();
            assert_eq!(revert.document().old_text(), before);
            assert_eq!(revert.document().new_text(), before);
            assert!(state.finish_review(keep));
            assert!(state.document().hunks().is_empty());
            assert_eq!(state.active_hunk(), None);
            assert!(!state.finish_review(revert));
            assert_eq!(state.document().new_text(), after);
        }
    }

    #[test]
    fn resolving_a_block_selects_the_next_remaining_hunk_in_both_layouts() {
        let document = DiffDocument::new(
            "old a\nmatch one\nmatch two\nold b\nmatch three\nmatch four\nold c\n",
            "new a\nmatch one\nmatch two\nnew b\nmatch three\nmatch four\nnew c\n",
        );
        let mut state = DiffState::new(document);
        assert!(state.go_to_hunk(1));
        assert!(!state.go_to_hunk(3));
        assert_eq!(state.active_hunk(), Some(1));
        for layout in [DiffLayout::Split, DiffLayout::Unified] {
            state.layout = layout;
            state.prepare();
            assert!(matches!(
                state.rows[state.hunk_rows[1].start],
                Row::Change { old: Some(3), .. }
            ));
        }
        let request = state.review_request(1, DiffReviewAction::Revert).unwrap();
        assert!(state.finish_review(request.resolve()));
        assert_eq!(state.active_hunk(), Some(1));
        assert!(state.reveal_hunk);
        assert_eq!(state.document().hunks()[1].old, 6..7);
    }

    #[test]
    fn aligns_the_shorter_replacement_with_the_matching_line() {
        let mut state = DiffState::new(DiffDocument::new(
            "start\nlet timeout = config.timeout();\nend\n",
            "start\n// a new comment\nlet timeout = config.timeout_ms();\nend\n",
        ));
        state.prepare();
        assert!(matches!(
            state.rows[1],
            Row::Change {
                old: None,
                new: Some(1),
                ..
            }
        ));
        assert!(matches!(
            state.rows[2],
            Row::Change {
                old: Some(1),
                new: Some(2),
                ..
            }
        ));
        state.layout = DiffLayout::Unified;
        state.prepare();
        assert!(matches!(
            state.rows[1],
            Row::Change {
                old: Some(1),
                new: None,
                counterpart: Some(2)
            }
        ));
        assert!(matches!(
            state.rows[3],
            Row::Change {
                old: None,
                new: Some(2),
                counterpart: Some(1)
            }
        ));
    }

    #[test]
    fn retained_expansion_survives_layout_changes_and_empty_inputs_are_numberless() {
        let prefix: String = (0..20).map(|line| format!("{line}\n")).collect();
        let mut state = DiffState::new(DiffDocument::new(
            format!("{prefix}old\n"),
            format!("{prefix}new\n"),
        ));
        state.prepare();
        assert_eq!(state.rows[0], Row::Gap { hunk: 0, count: 17 });
        state.expanded.insert(0, Expansion { top: 0, bottom: 4 });
        state.layout = DiffLayout::Unified;
        state.prepare();
        assert_eq!(state.rows[0], Row::Gap { hunk: 0, count: 13 });
        state.set_document(DiffDocument::new("", "first"));
        state.prepare();
        assert_eq!(state.rows.len(), 2);
        assert!(matches!(
            state.rows[0],
            Row::Change {
                old: None,
                new: Some(0),
                ..
            }
        ));
        assert_eq!(
            state.rows[1],
            Row::MissingNewline {
                old: false,
                new: true
            }
        );
        state.set_document(DiffDocument::new("", ""));
        state.prepare();
        assert!(state.rows.is_empty());
    }

    #[test]
    fn compares_final_newlines_and_styles_utf8_ranges() {
        let document = DiffDocument::new("é\r\n旧\n", "é\r\n旧");
        assert_eq!(
            document.hunks(),
            &[DiffHunk {
                old: 1..2,
                new: 1..2
            }]
        );
        assert_eq!(visible_line(&document.line(0, 0)), "é");
        let text = "海色 + café";
        let spans = inline_spans(text, "青色 + 茶", DiffInline::Word, Color::Success);
        assert_eq!(
            spans
                .iter()
                .map(|span| &text[span.range.clone()])
                .collect::<Vec<_>>(),
            ["海色", "café"]
        );
        let spans = inline_spans(text, "青色 + 茶", DiffInline::Character, Color::Success);
        assert_eq!(
            spans
                .iter()
                .map(|span| &text[span.range.clone()])
                .collect::<Vec<_>>(),
            ["海", "café"]
        );
    }
}
