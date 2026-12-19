// Native input routing following MyGO ui/richtext/input.go and ime.go.
use super::{
    Composition, RichTextEditor,
    layout::{byte_at, padding},
    ordered,
};
use crate::richtext::{InlineFormat, ListKind, ParagraphStyle, Text};
use parley::{Affinity, Cursor, Selection};
use plico::{Align, KeyEvent, Modifiers, StandardShortcut};
use plico_renderer::{
    ImeEvent, KeyPhase, MultiClickSettings, Point, PointerButton, PointerEvent, PointerId,
    PointerPhase, PointerType, UiEvent, WidgetChanges, WidgetEventResult,
    platform::{EffectPayload, allowed_external_url},
};
use std::{ops::Range, time::Duration};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectionUnit {
    Caret,
    Word,
    Paragraph,
}

#[derive(Clone, Copy)]
struct Press {
    pointer: PointerId,
    kind: PointerType,
    point: Point,
    time: Duration,
    unit: SelectionUnit,
}

#[derive(Clone, Copy)]
struct Drag {
    press: Press,
    initial: [usize; 2],
}

#[derive(Default)]
pub(super) struct PointerSelection {
    settings: MultiClickSettings,
    last: Option<Press>,
    drag: Option<Drag>,
}

impl PointerSelection {
    pub(super) fn set_settings(&mut self, settings: MultiClickSettings) {
        let settings = settings.normalized();
        if self.settings != settings {
            self.settings = settings;
            self.last = None;
        }
    }

    pub(super) fn cancel(&mut self) {
        self.last = None;
        self.drag = None;
    }

    fn press(&mut self, event: &PointerEvent, now: Duration) -> Press {
        let pointer = event.properties.id;
        let kind = event.properties.pointer_type;
        let point = event.position;
        let unit = self
            .last
            .filter(|last| {
                event.modifiers.is_empty()
                    && last.pointer == pointer
                    && last.kind == kind
                    && now
                        .checked_sub(last.time)
                        .is_some_and(|elapsed| self.settings.accepts(last.point, point, elapsed))
            })
            .map_or(SelectionUnit::Caret, |last| match last.unit {
                SelectionUnit::Caret => SelectionUnit::Word,
                SelectionUnit::Word | SelectionUnit::Paragraph => SelectionUnit::Paragraph,
            });
        let press = Press {
            pointer,
            kind,
            point,
            time: now,
            unit,
        };
        self.last = event.modifiers.is_empty().then_some(press);
        press
    }
}

fn word_class(grapheme: &str) -> (bool, bool) {
    let ch = grapheme.chars().next().unwrap_or_default();
    let is_word = ch.is_alphanumeric() || ch == '_';
    let stands_alone = matches!(ch, '\u{30fc}' | '\u{ff70}')
        || is_word
            && matches!(
                ch.script(),
                Script::Han | Script::Hiragana | Script::Katakana
            );
    (is_word, stands_alone)
}

// MyGO treats each Han or kana character as a word. Keep combining marks and
// emoji sequences attached to their grapheme while finding those boundaries.
fn word_at(text: &Text, caret: usize) -> Range<usize> {
    let (_, start, paragraph) = text.locate(caret);
    let line: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
    let target = byte_at(&line, caret - start).min(line.len().saturating_sub(1));
    let mut range = start..start;
    let mut last = None;
    for (byte, grapheme) in line.grapheme_indices(true) {
        let (word, stand_alone) = word_class(grapheme);
        if last.is_none_or(|(previous, alone)| previous != word || alone || stand_alone) {
            if byte > target {
                break;
            }
            range.start = range.end;
        }
        range.end += grapheme.chars().count();
        last = Some((word, stand_alone));
    }
    range
}

impl SelectionUnit {
    fn range(self, text: &Text, position: usize) -> Range<usize> {
        match self {
            Self::Caret => position..position,
            Self::Word => word_at(text, position),
            Self::Paragraph => {
                let paragraph = text.paragraph_range(position);
                paragraph.start..(paragraph.end + 1).min(text.len())
            }
        }
    }
}

// NSTextView advances to a paragraph's end. GTK and Windows advance to
// the next paragraph's start.
fn paragraph_step(text: &Text, caret: usize, down: bool, mac: bool) -> (usize, Affinity) {
    let paragraph = text.paragraph_range(caret);
    if !down {
        let start = if caret == paragraph.start && caret > 0 {
            text.paragraph_range(caret - 1).start
        } else {
            paragraph.start
        };
        return (start, Affinity::Downstream);
    }
    if !mac {
        return ((paragraph.end + 1).min(text.len()), Affinity::Downstream);
    }
    let end = if caret == paragraph.end && caret < text.len() {
        text.paragraph_range(caret + 1).end
    } else {
        paragraph.end
    };
    (end, Affinity::Upstream)
}

impl RichTextEditor {
    pub(super) fn input(&mut self, event: &UiEvent) -> WidgetEventResult {
        match event {
            UiEvent::TextInput(_) | UiEvent::Paste(_) | UiEvent::Ime(_) if self.read_only => {
                WidgetEventResult::IGNORED
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down => self.key(key),
            UiEvent::TextInput(text) if self.composition.text.is_empty() => self.edit(|editor| {
                editor.document.type_with_options(
                    text.clone(),
                    editor.now,
                    editor.markdown_shortcuts,
                )
            }),
            UiEvent::Paste(text) => self.edit(|editor| editor.document.insert_text(text)),
            UiEvent::Ime(
                ImeEvent::Preedit { text, cursor } | ImeEvent::StyledPreedit { text, cursor, .. },
            ) => {
                let (anchor, head) = cursor.unwrap_or((text.len(), text.len()));
                let scalar = |byte: usize| {
                    text[..text.floor_char_boundary(byte.min(text.len()))]
                        .chars()
                        .count()
                };
                self.composition = Composition {
                    text: text.clone(),
                    anchor: scalar(anchor),
                    cursor: scalar(head),
                    decorations: if let UiEvent::Ime(ImeEvent::StyledPreedit { spans, .. }) = event
                    {
                        spans
                            .iter()
                            .filter(|span| span.valid_for(text))
                            .map(|span| {
                                (scalar(span.range.start)..scalar(span.range.end), span.style)
                            })
                            .collect()
                    } else {
                        Vec::new()
                    },
                };
                self.reveal = true;
                WidgetEventResult::HANDLED
            }
            UiEvent::Ime(ImeEvent::SelectRange(range)) => {
                let (text, _) = self.document.view_snapshot();
                self.document.set_selection(
                    text.utf16_boundary(range.start).0,
                    text.utf16_boundary(range.end).0,
                );
                self.composition = Composition::default();
                self.reveal = true;
                WidgetEventResult::selection_changed_result()
            }
            UiEvent::Ime(ImeEvent::Commit(text)) => {
                self.edit(|editor| editor.document.insert_text(text))
            }
            UiEvent::Ime(ImeEvent::CommitWithSelection { text, selection }) => {
                let [anchor, caret] = self.document.selection();
                let start = if text.is_empty() {
                    caret
                } else {
                    anchor.min(caret)
                };
                self.edit(|editor| {
                    let changed = !text.is_empty() && editor.document.insert_text(text);
                    let (text, [_, caret]) = editor.document.view_snapshot();
                    let context = surrounding(&text, [start, caret], 4000);
                    if let Some([anchor, caret]) =
                        selection.resolve(context.endpoints[0]..context.endpoints[1])
                        && let (Some(left), Some(right)) =
                            (context.text.get(..anchor), context.text.get(..caret))
                    {
                        editor.document.set_selection(
                            context.start + left.chars().count(),
                            context.start + right.chars().count(),
                        );
                    }
                    changed
                })
                .with_selection_changed()
            }
            UiEvent::Ime(ImeEvent::Disabled) => {
                self.composition = Composition::default();
                self.reveal = true;
                WidgetEventResult::HANDLED
            }
            UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            }) => {
                let (text, [_, caret]) = self.document.view_snapshot();
                let context = surrounding(
                    &text,
                    [caret; 2],
                    before_bytes.saturating_add(*after_bytes).max(2048),
                );
                let mut start = context.endpoints[1].saturating_sub(*before_bytes);
                let mut end = context.endpoints[1]
                    .saturating_add(*after_bytes)
                    .min(context.text.len());
                while !context.text.is_char_boundary(start) {
                    start -= 1;
                }
                while !context.text.is_char_boundary(end) {
                    end += 1;
                }
                let range = context.start + context.text[..start].chars().count()
                    ..context.start + context.text[..end].chars().count();
                self.edit(|editor| editor.document.replace_range(range, ""))
            }
            UiEvent::Ime(ImeEvent::DeleteRange { offset, length }) => {
                let (text, [_, caret]) = self.document.view_snapshot();
                let context = surrounding(&text, [caret; 2], 4000);
                let range = context.endpoints[1]
                    .checked_add_signed(*offset)
                    .and_then(|start| {
                        let end = start.checked_add(*length)?;
                        let before = context.text.get(..start)?.chars().count();
                        let count = context.text.get(start..end)?.chars().count();
                        let start = context.start + before;
                        Some(start..start + count)
                    });
                let Some(range) = range.filter(|r| !r.is_empty()) else {
                    return WidgetEventResult::IGNORED;
                };
                self.edit(|editor| editor.document.delete_preserving_selection(range))
            }
            UiEvent::Pointer(pointer) => self.select_pointer(pointer),
            UiEvent::Wheel(wheel) if wheel.delta_y.is_finite() => {
                self.scroll = (self.scroll + wheel.delta_y).max(0.);
                self.reveal = false;
                WidgetEventResult::HANDLED
            }
            _ => WidgetEventResult::IGNORED,
        }
    }

    fn select_pointer(&mut self, pointer: &PointerEvent) -> WidgetEventResult {
        let drag = self.pointer_selection.drag;
        if drag.is_some_and(|drag| drag.press.pointer != pointer.properties.id) {
            return WidgetEventResult::IGNORED;
        }
        match pointer.phase {
            PointerPhase::Down
                if pointer.button == Some(PointerButton::Secondary)
                    || (cfg!(target_os = "macos")
                        && pointer.button == Some(PointerButton::Primary)
                        && pointer.modifiers == Modifiers::CONTROL) =>
            {
                self.pointer_selection.cancel();
                self.pressed_link = None;
                self.open_edit_menu(Some(pointer.position))
            }
            PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                self.begin_selection(pointer)
            }
            PointerPhase::Down => {
                self.pointer_selection.last = None;
                WidgetEventResult::IGNORED
            }
            PointerPhase::Move if let Some(drag) = drag => self.extend_selection(pointer, drag),
            PointerPhase::Up
                if pointer
                    .button
                    .is_none_or(|button| button == PointerButton::Primary)
                    && let Some(drag) = drag =>
            {
                self.pointer_selection.drag = None;
                let traveled = (pointer.position.x - drag.press.point.x)
                    .hypot(pointer.position.y - drag.press.point.y);
                if traveled > self.pointer_selection.settings.distance {
                    self.pointer_selection.last = None;
                }
                if let Some(url) = self.pressed_link.take()
                    && self.document.selection()[0] == self.document.selection()[1]
                    && traveled < 4.
                    && self.link_at(pointer.position) == Some(url.as_str())
                {
                    self.open_link(url);
                }
                WidgetEventResult::HANDLED
            }
            PointerPhase::Cancel => {
                self.pointer_selection.cancel();
                self.pressed_link = None;
                WidgetEventResult::HANDLED
            }
            PointerPhase::Leave => {
                self.pointer_selection.last = None;
                self.pressed_link = None;
                WidgetEventResult::HANDLED
            }
            _ => WidgetEventResult::IGNORED,
        }
    }

    pub(super) fn open_link(&mut self, url: String) -> bool {
        if let Some(handler) = &mut self.link_handler {
            handler(&url);
        } else if allowed_external_url(&url).is_some() {
            self.effects.push(EffectPayload::OpenUrl { url });
        } else {
            return false;
        }
        true
    }

    fn begin_selection(&mut self, pointer: &PointerEvent) -> WidgetEventResult {
        let Some((hit, paragraph, affinity)) = self.hit(pointer.position) else {
            self.pointer_selection.cancel();
            return WidgetEventResult::IGNORED;
        };
        let position = self.committed_position(hit);
        let press = self.pointer_selection.press(pointer, self.now);
        let single = press.unit == SelectionUnit::Caret;
        self.pressed_link = (single && pointer.modifiers.is_empty())
            .then(|| self.link_at(pointer.position).map(str::to_owned))
            .flatten();
        let task = (single && !self.read_only && self.composition.text.is_empty())
            .then(|| self.task_at(pointer.position, paragraph))
            .flatten();
        self.composition = Composition::default();
        self.preferred_x = None;
        if let Some(index) = task {
            self.pointer_selection.cancel();
            self.pressed_link = None;
            return self.edit(|editor| editor.document.toggle_checked(index));
        }
        if single {
            self.move_to(position, affinity, pointer.modifiers.shift());
        } else {
            let range = press.unit.range(&self.document.text(), position);
            self.document.set_selection(range.start, range.end);
            self.affinity = Affinity::Upstream;
            self.reveal = true;
        }
        self.pointer_selection.drag = Some(Drag {
            press,
            initial: self.document.selection(),
        });
        WidgetEventResult::selection_changed_result()
    }

    fn extend_selection(&mut self, pointer: &PointerEvent, drag: Drag) -> WidgetEventResult {
        let mut point = pointer.position;
        // Hit-test a line in the prepared viewport, then move the viewport
        // toward the pointer for the next drag event.
        let pad = f64::from(padding(self.theme)[1]);
        point.y = point.y.clamp(pad, (f64::from(self.size[1]) - pad).max(pad));
        let Some((position, _, affinity)) = self.hit(point) else {
            return WidgetEventResult::HANDLED;
        };
        if drag.press.unit == SelectionUnit::Caret {
            self.move_to(position, affinity, true);
        } else {
            let range = drag.press.unit.range(&self.document.text(), position);
            let [start, end] = drag.initial;
            if range.start < start {
                self.document.set_selection(end, range.start);
                self.affinity = Affinity::Downstream;
            } else {
                self.document.set_selection(start, range.end.max(end));
                self.affinity = Affinity::Upstream;
            }
            self.reveal = true;
        }
        let distance = (pointer.position.x - drag.press.point.x)
            .hypot(pointer.position.y - drag.press.point.y);
        if distance > self.pointer_selection.settings.distance {
            self.pointer_selection.last = None;
        }
        if self.document.selection() != drag.initial || distance >= 4. {
            self.pressed_link = None;
        }
        let overshoot = pointer.position.y - point.y;
        if overshoot != 0. {
            self.scroll =
                (self.scroll + overshoot).clamp(0., self.max_scroll(&self.document.text()));
            self.reveal = false;
        }
        WidgetEventResult::selection_changed_result()
    }

    pub(super) fn edit(&mut self, change: impl FnOnce(&mut Self) -> bool) -> WidgetEventResult {
        self.composition = Composition::default();
        self.affinity = Affinity::Downstream;
        self.preferred_x = None;
        self.reveal = true;
        if change(self) {
            WidgetEventResult::VALUE_CHANGED.with_selection_changed()
        } else {
            WidgetEventResult::HANDLED
        }
    }

    pub(super) fn move_to(&mut self, position: usize, affinity: Affinity, extend: bool) {
        let anchor = if extend {
            self.document.selection()[0]
        } else {
            position
        };
        self.document.set_selection(anchor, position);
        self.affinity = affinity;
        self.reveal = true;
    }

    fn committed_position(&self, shown: usize) -> usize {
        if self.composition.text.is_empty() {
            return shown;
        }
        let range = ordered(self.document.selection());
        let mark_end = range.start + self.composition.text.chars().count();
        if shown < range.start {
            shown
        } else if shown <= mark_end {
            range.start
        } else {
            shown - mark_end + range.end
        }
    }

    fn key(&mut self, key: &KeyEvent) -> WidgetEventResult {
        let extend = key.modifiers.shift();
        let (text, selection) = self.document.view_snapshot();
        let range = ordered(selection);
        let caret = selection[1];
        if !self.composition.text.is_empty() {
            if key.key == "Escape" {
                self.composition = Composition::default();
                self.reveal = true;
                return WidgetEventResult::handled_consuming_key_text();
            }
            return WidgetEventResult::IGNORED;
        }
        if !key.repeat
            && ((key.key == "ContextMenu" && key.modifiers.is_empty())
                || (key.key == "F10" && key.modifiers == Modifiers::SHIFT))
        {
            return self.open_edit_menu(None);
        }
        if key.matches_standard_shortcut(StandardShortcut::Copy) {
            self.copy_rich(&text.slice(range));
            return WidgetEventResult::handled_consuming_key_text();
        }
        if key.matches_standard_shortcut(StandardShortcut::SelectAll) {
            self.select_all(text.len());
            return WidgetEventResult::handled_consuming_key_text().with_selection_changed();
        }
        if !self.read_only
            && let Some(response) = self.edit_key(key, &text, range.clone(), caret)
        {
            return response;
        }
        let modifiers = key.modifiers - Modifiers::SHIFT;
        let mac = cfg!(target_os = "macos");
        let by_word = modifiers
            == if mac {
                Modifiers::ALT
            } else {
                Modifiers::CONTROL
            };
        let next = match key.key.as_str() {
            "ArrowLeft" | "ArrowRight" => {
                if !mac && modifiers == Modifiers::ALT {
                    return WidgetEventResult::IGNORED;
                }
                let forward = key.key == "ArrowRight";
                self.preferred_x = None;
                if mac && modifiers == Modifiers::META {
                    Some(self.line_edge(&text, caret, forward))
                } else if by_word {
                    Some((
                        self.word_boundary(&text, caret, forward),
                        Affinity::Downstream,
                    ))
                } else if !extend && !range.is_empty() {
                    Some((
                        if forward { range.end } else { range.start },
                        Affinity::Downstream,
                    ))
                } else {
                    self.horizontal(&text, caret, forward)
                }
            }
            "ArrowUp" | "ArrowDown" if mac && modifiers == Modifiers::META => {
                self.preferred_x = None;
                Some((
                    if key.key == "ArrowDown" {
                        text.len()
                    } else {
                        0
                    },
                    Affinity::Downstream,
                ))
            }
            "ArrowUp" | "ArrowDown" if by_word => {
                self.preferred_x = None;
                Some(paragraph_step(&text, caret, key.key == "ArrowDown", mac))
            }
            "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown" => {
                let Some(lines) = self.vertical_lines(key) else {
                    return WidgetEventResult::IGNORED;
                };
                let [anchor, head] = selection;
                let (origin, affinity) = self.vertical_start([anchor, head], lines, extend);
                if !extend && anchor != head {
                    self.preferred_x = None;
                }
                self.vertical(&text, origin, affinity, lines)
                    .or(Some((origin, affinity)))
            }
            "Home" | "End" => {
                self.preferred_x = None;
                let end = key.key == "End";
                if modifiers == Modifiers::CONTROL {
                    Some((if end { text.len() } else { 0 }, Affinity::Downstream))
                } else {
                    Some(self.line_edge(&text, caret, end))
                }
            }
            _ => return WidgetEventResult::IGNORED,
        };
        if let Some((position, affinity)) = next {
            self.move_to(position, affinity, extend);
        }
        WidgetEventResult::handled_consuming_key_text().with_selection_changed()
    }

    fn edit_key(
        &mut self,
        key: &KeyEvent,
        text: &crate::richtext::Text,
        range: std::ops::Range<usize>,
        caret: usize,
    ) -> Option<WidgetEventResult> {
        let primary = key.modifiers.primary_shortcut();
        let extend = key.modifiers.shift();
        if key.matches_standard_shortcut(StandardShortcut::Cut) && !range.is_empty() {
            return Some(
                if self.cut(&text.slice(range.clone()), range).value_changed() {
                    WidgetEventResult::value_changed_consuming_key_text().with_selection_changed()
                } else {
                    WidgetEventResult::handled_consuming_key_text()
                },
            );
        }
        let match_style = primary && extend && key.key_without_modifiers.eq_ignore_ascii_case("v");
        if match_style || key.matches_standard_shortcut(StandardShortcut::Paste) {
            self.request_rich_paste(match_style, false);
            return Some(WidgetEventResult::handled_consuming_key_text());
        }
        let semantic_key = key.key_without_modifiers.to_ascii_lowercase();
        if primary && !extend && semantic_key == "k" {
            if let Some(callback) = &mut self.link_command {
                if !key.repeat {
                    callback();
                    return Some(WidgetEventResult::handled_with(
                        WidgetChanges::HOST_VIEW | WidgetChanges::CONSUME_KEY_TEXT,
                    ));
                }
            } else if !key.repeat && !range.is_empty() {
                let selected = text.text_in(range);
                let selected = selected.trim();
                let is_url = !selected.contains(char::is_whitespace)
                    && ["http://", "https://", "mailto:", "www."]
                        .iter()
                        .any(|prefix| selected.starts_with(prefix));
                if is_url && self.document.set_link(selected) {
                    return Some(WidgetEventResult::value_changed_consuming_key_text());
                }
            }
            return Some(WidgetEventResult::handled_consuming_key_text());
        }
        if let Some(changed) = self.format_shortcut(key, &semantic_key) {
            return Some(if changed {
                WidgetEventResult::value_changed_consuming_key_text()
            } else {
                WidgetEventResult::handled_consuming_key_text()
            });
        }
        if primary && matches!(semantic_key.as_str(), "z" | "y") {
            let redo = extend || semantic_key == "y";
            let result = self.edit(|editor| {
                if redo {
                    editor.document.redo()
                } else {
                    editor.document.undo()
                }
            });
            return Some(if result.value_changed() {
                WidgetEventResult::value_changed_consuming_key_text().with_selection_changed()
            } else {
                WidgetEventResult::handled_consuming_key_text()
            });
        }
        let navigation_key = key.key.as_str();
        let style = text.paragraph_style_at(caret);
        if navigation_key == "Backspace"
            && key.modifiers.is_empty()
            && range.is_empty()
            && caret == text.paragraph_range(caret).start
            && special(style)
        {
            self.document.format_paragraphs(unstyle);
            return Some(WidgetEventResult::value_changed_consuming_key_text());
        }
        if navigation_key == "Tab" && (key.modifiers - Modifiers::SHIFT).is_empty() {
            if style.list != ListKind::None {
                self.document.indent(if extend { -1 } else { 1 });
                return Some(WidgetEventResult::value_changed_consuming_key_text());
            }
            if style.code_block && !extend {
                self.edit(|editor| editor.document.insert_text("\t"));
                return Some(
                    WidgetEventResult::value_changed_consuming_key_text().with_selection_changed(),
                );
            }
        }
        if matches!(navigation_key, "Backspace" | "Delete") {
            let next = if range.is_empty() {
                let forward = navigation_key == "Delete";
                let boundary = if primary || key.modifiers.alt() {
                    self.word_boundary(text, caret, forward)
                } else {
                    Self::grapheme_boundary(text, caret, forward)
                };
                ordered([caret, boundary])
            } else {
                range
            };
            return Some(self.edit(|editor| editor.document.replace_range(next, "")));
        }
        if navigation_key == "Enter" && key.modifiers.is_empty() {
            return Some(
                if self
                    .edit(|editor| {
                        editor
                            .document
                            .insert_paragraph_break(editor.markdown_shortcuts)
                    })
                    .value_changed()
                {
                    WidgetEventResult::value_changed_consuming_key_text().with_selection_changed()
                } else {
                    WidgetEventResult::handled_consuming_key_text()
                },
            );
        }
        None
    }

    fn format_shortcut(&self, key: &KeyEvent, name: &str) -> Option<bool> {
        let command = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        let document = &self.document;
        let revision = document.revision();
        if key.modifiers == command {
            match name {
                "b" => document.toggle(InlineFormat::Bold),
                "i" => document.toggle(InlineFormat::Italic),
                "u" => document.toggle(InlineFormat::Underline),
                "[" => document.indent(-1),
                "]" => document.indent(1),
                "e" if cfg!(target_os = "macos") => document.toggle(InlineFormat::Code),
                "e" => document.set_align(Align::Center),
                "l" if !cfg!(target_os = "macos") => document.set_align(Align::Start),
                "r" if !cfg!(target_os = "macos") => document.set_align(Align::End),
                _ => return None,
            };
        } else if key.modifiers == command | Modifiers::SHIFT {
            match name {
                "x" => document.toggle(InlineFormat::Strikethrough),
                "e" if !cfg!(target_os = "macos") => document.toggle(InlineFormat::Code),
                "l" => document.toggle_list(ListKind::Tasks),
                "7" => document.toggle_list(ListKind::Numbers),
                "8" => document.toggle_list(ListKind::Bullets),
                _ if key.code == "Digit7" => document.toggle_list(ListKind::Numbers),
                _ if key.code == "Digit8" => document.toggle_list(ListKind::Bullets),
                _ => return None,
            };
        } else if key.modifiers == command | Modifiers::ALT {
            let level = name.parse::<u8>().ok().filter(|&i| i <= 6)?;
            document.set_heading(level);
        } else {
            return None;
        }
        Some(document.revision() != revision)
    }

    fn horizontal(
        &self,
        text: &crate::richtext::Text,
        caret: usize,
        forward: bool,
    ) -> Option<(usize, Affinity)> {
        let (index, start, _) = text.locate(caret);
        if let Some(shaped) = self.shaped(index) {
            let cursor = shaped.cursor(caret - start, self.affinity);
            let next = if forward {
                cursor.next_visual(&shaped.layout)
            } else {
                cursor.previous_visual(&shaped.layout)
            };
            if next != cursor {
                return Some((start + shaped.rune_at(next.index()), next.affinity()));
            }
        }
        Some((
            Self::grapheme_boundary(text, caret, forward),
            Affinity::Downstream,
        ))
    }

    fn grapheme_boundary(text: &crate::richtext::Text, caret: usize, forward: bool) -> usize {
        let (_, start, paragraph) = text.locate(caret);
        let line: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
        let byte = byte_at(&line, caret - start);
        let mut boundaries = line.grapheme_indices(true).map(|(index, _)| index);
        let adjacent = if forward {
            boundaries
                .find(|&i| i > byte)
                .or((byte < line.len()).then_some(line.len()))
        } else {
            boundaries.take_while(|&i| i < byte).last()
        };
        adjacent.map_or_else(
            || {
                if forward {
                    caret.saturating_add(1).min(text.len())
                } else {
                    caret.saturating_sub(1)
                }
            },
            |index| start + line[..index].chars().count(),
        )
    }

    fn word_boundary(&self, text: &crate::richtext::Text, caret: usize, forward: bool) -> usize {
        let (index, start, _) = text.locate(caret);
        if let Some(shaped) = self.shaped(index) {
            let cursor = shaped.cursor(caret - start, self.affinity);
            let next = if forward {
                cursor.next_logical_word(&shaped.layout)
            } else {
                cursor.previous_logical_word(&shaped.layout)
            };
            if next.index() != cursor.index() {
                return start + shaped.rune_at(next.index());
            }
        }
        Self::grapheme_boundary(text, caret, forward)
    }

    fn line_edge(&self, text: &Text, caret: usize, end: bool) -> (usize, Affinity) {
        let (index, start, _) = text.locate(caret);
        if let Some(shaped) = self.shaped(index) {
            let cursor = Selection::from(shaped.cursor(caret - start, self.affinity));
            let moved = if end {
                cursor.line_end(&shaped.layout, false)
            } else {
                cursor.line_start(&shaped.layout, false)
            };
            (
                start + shaped.rune_at(moved.focus().index()),
                moved.focus().affinity(),
            )
        } else {
            let paragraph = text.paragraph_range(caret);
            (
                if end { paragraph.end } else { paragraph.start },
                Affinity::Downstream,
            )
        }
    }

    fn vertical_lines(&self, key: &KeyEvent) -> Option<isize> {
        match key.key.as_str() {
            "ArrowUp" | "ArrowDown" if (key.modifiers - Modifiers::SHIFT).is_empty() => {
                Some(if key.key == "ArrowUp" { -1 } else { 1 })
            }
            "PageUp" | "PageDown" => {
                let height = self.size[1] - 2. * padding(self.theme)[1];
                let line_height = f32::from(self.theme.metrics.font_size) * 1.3;
                let lines = ((height / line_height) as isize).saturating_sub(1).max(1);
                Some(if key.key == "PageUp" { -lines } else { lines })
            }
            _ => None,
        }
    }

    fn vertical_start(
        &self,
        [anchor, head]: [usize; 2],
        lines: isize,
        extend: bool,
    ) -> (usize, Affinity) {
        if extend {
            return (head, self.affinity);
        }
        let position = if lines > 0 {
            anchor.max(head)
        } else {
            anchor.min(head)
        };
        let affinity = if position == head {
            self.affinity
        } else {
            Affinity::Downstream
        };
        (position, affinity)
    }

    fn page_y(&self, index: usize, caret: parley::BoundingBox, lines: isize) -> f64 {
        let above = self
            .shaped(index)
            .map_or(0., |shaped| f64::from(shaped.above));
        self.heights.top(index)
            + above
            + (caret.y0 + caret.y1) * 0.5
            + lines as f64 * caret.height()
    }

    pub(super) fn prepare_navigation(
        &mut self,
        text: &mut plico_renderer::TextContext,
        key: &KeyEvent,
    ) {
        if !self.composition.text.is_empty() || key.phase != KeyPhase::Down {
            return;
        }
        let Some(lines) = self.vertical_lines(key) else {
            return;
        };
        let (document, selection) = self.document.view_snapshot();
        let (caret, affinity) = self.vertical_start(selection, lines, key.modifiers.shift());
        let (index, start, _) = document.locate(caret);
        self.ensure(text, &document, index);
        if let Some(neighbor) = index.checked_add_signed(lines.signum())
            && neighbor < document.paragraph_count()
        {
            self.ensure(text, &document, neighbor);
        }
        if lines.unsigned_abs() == 1 {
            return;
        }
        let Some(shape) = self.shaped(index) else {
            return;
        };
        let geometry = shape
            .cursor(caret - start, affinity)
            .geometry(&shape.layout, 1.);
        let target = self.page_y(index, geometry, lines);
        // Measuring an estimated paragraph can change the hit. Resolve that
        // estimate now, without shaping every paragraph between the two pages.
        while target >= 0. && target < self.heights.top(document.paragraph_count()) {
            let paragraph = self.heights.at(target);
            if self.shaped(paragraph).is_some() {
                break;
            }
            self.ensure(text, &document, paragraph);
        }
    }

    fn vertical(
        &mut self,
        text: &crate::richtext::Text,
        caret: usize,
        affinity: Affinity,
        lines: isize,
    ) -> Option<(usize, Affinity)> {
        let (index, start, _) = text.locate(caret);
        let shape = self.shaped(index)?;
        let cursor = shape.cursor(caret - start, affinity);
        let geometry = cursor.geometry(&shape.layout, 1.);
        let x = self.preferred_x.unwrap_or(shape.left + geometry.x0 as f32);
        let y = ((geometry.y0 + geometry.y1) * 0.5) as f32;
        let current = shape
            .layout
            .lines()
            .position(|line| y <= line.metrics().block_max_coord)?;
        let down = lines > 0;
        let direction = lines.signum();
        let neighbor = current
            .checked_add_signed(direction)
            .filter(|&n| n < shape.layout.len());
        self.preferred_x = Some(x);
        if lines.unsigned_abs() > 1 {
            let target = self.page_y(index, geometry, lines);
            if target < 0. || target >= self.heights.top(text.paragraph_count()) {
                return Some((if down { text.len() } else { 0 }, Affinity::Downstream));
            }
            let paragraph = self.heights.at(target);
            if let Some(shaped) = self.shaped(paragraph) {
                let y = (target - self.heights.top(paragraph)) as f32 - shaped.above;
                let target = Cursor::from_point(&shaped.layout, x - shaped.left, y);
                let position = text.leaf_at(paragraph).0 + shaped.rune_at(target.index());
                if position != caret {
                    return Some((position, target.affinity()));
                }
            }
        }
        let (index, line) = if let Some(line) = neighbor {
            (index, line)
        } else {
            let Some(index) = index
                .checked_add_signed(direction)
                .filter(|&n| n < text.paragraph_count())
            else {
                return Some((if down { text.len() } else { 0 }, Affinity::Downstream));
            };
            let layout = &self.shaped(index)?.layout;
            (
                index,
                if down {
                    0
                } else {
                    layout.len().saturating_sub(1)
                },
            )
        };
        let shaped = self.shaped(index)?;
        let metrics = *shaped.layout.get(line)?.metrics();
        let y = (metrics.block_min_coord + metrics.block_max_coord) * 0.5;
        let target = Cursor::from_point(&shaped.layout, x - shaped.left, y);
        let result = (
            text.leaf_at(index).0 + shaped.rune_at(target.index()),
            target.affinity(),
        );
        Some(result)
    }
}

fn special(style: &ParagraphStyle) -> bool {
    style.list != ListKind::None
        || style.heading > 0
        || style.quote
        || style.code_block
        || style.indent > 0
}

fn unstyle(style: &mut ParagraphStyle) {
    if style.list != ListKind::None {
        if style.indent > 0 {
            style.indent -= 1;
        } else {
            style.list = ListKind::None;
            style.checked = false;
        }
    } else if style.heading > 0 {
        style.heading = 0;
    } else if style.quote {
        style.quote = false;
        style.quote_depth = 0;
    } else if style.code_block {
        style.code_block = false;
    } else {
        style.indent = style.indent.saturating_sub(1);
    }
}

struct Surrounding {
    text: String,
    endpoints: [usize; 2],
    start: usize,
}

fn surrounding(text: &crate::richtext::Text, selection: [usize; 2], context: usize) -> Surrounding {
    let range = ordered(selection);
    let start = range.start.saturating_sub(context);
    let end = range.end.saturating_add(context).min(text.len());
    let text = text.text_in(start..end);
    let endpoints = selection.map(|offset| byte_at(&text, offset - start));
    Surrounding {
        text,
        endpoints,
        start,
    }
}
