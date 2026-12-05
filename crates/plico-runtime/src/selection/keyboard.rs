//! Read-only caret navigation following MyGO ui/textselection.go (e577a4d7).
use super::*;
use plico::{KeyEvent, Modifiers};
use plico_renderer::paragraph::{VisualCaret, VisualCarets};

#[derive(Default)]
pub(super) struct Navigation {
    caret: VisualCaret,
    column: Option<f32>,
    reveal: Option<Endpoint>,
}

impl Paragraph {
    fn visual_carets(&self) -> &VisualCarets {
        self.visual_carets
            .get_or_init(|| Box::new(VisualCarets::new(&self.layout, &self.text)))
    }

    fn keyboard_caret_rect(&self, caret: VisualCaret) -> Option<[f32; 4]> {
        self.visual_carets()
            .caret_rect(caret)
            .or_else(|| self.layout.caret_rect(caret.byte))
    }
}

impl TextSelection {
    pub(super) fn neighbor(&self, index: usize, forward: bool) -> Option<&Paragraph> {
        let paragraph = &self.paragraphs[index];
        let position = if forward {
            paragraph.group_index + 1
        } else {
            paragraph.group_index.checked_sub(1)?
        };
        let &index = self
            .groups
            .get(&paragraph.group)?
            .document_order
            .get(position)?;
        self.paragraphs.get(index)
    }
}

impl Adapter {
    pub(super) fn navigate_text_selection(&mut self, engine: &Engine, key: &KeyEvent) -> bool {
        // A separately focused input, link or control keeps its normal key handling.
        if self.focused.is_some() || self.selection.dragging {
            return false;
        }
        let Some((head, caret, column)) = self.text_navigation_target(engine, key) else {
            return false;
        };
        self.selection.head = Some(head);
        if !key.modifiers.shift() {
            self.selection.anchor = Some(head);
        }
        self.selection.keyboard = Navigation {
            caret,
            column,
            reveal: Some(head),
        };
        self.reveal_target = Some(head.entity);
        self.selection_dirty = true;
        true
    }

    fn text_navigation_target(
        &self,
        engine: &Engine,
        key: &KeyEvent,
    ) -> Option<(Endpoint, VisualCaret, Option<f32>)> {
        let head = self.selection.head?;
        let index = *self.selection.paragraph_indices.get(&head.entity)?;
        let paragraph = &self.selection.paragraphs[index];
        if !self.modal_allows(engine, head.entity) {
            return None;
        }
        let modifiers = key.modifiers - Modifiers::SHIFT;
        let key_name = key.key.as_str();
        let mac = cfg!(target_os = "macos");
        let word_move = match crate::input::word::shortcut(key_name, key.modifiers, mac) {
            Some(plico::InputEdit::MoveWord { right, .. }) => Some(right),
            _ => None,
        };
        let document_edge =
            (mac && modifiers == Modifiers::META && matches!(key_name, "ArrowUp" | "ArrowDown"))
                || (modifiers == Modifiers::CONTROL && matches!(key_name, "Home" | "End"));
        let line_edge =
            mac && modifiers == Modifiers::META && matches!(key_name, "ArrowLeft" | "ArrowRight");
        if !modifiers.is_empty() && !document_edge && !line_edge && word_move.is_none() {
            return None;
        }
        let affinity = self.selection.keyboard.caret;
        let from = VisualCaret {
            byte: head.byte,
            upstream: affinity.byte == head.byte && affinity.upstream,
        };
        let forward = matches!(key_name, "ArrowRight" | "ArrowDown" | "End");
        let mut column = None;
        let (target, caret) = if let Some(right) = word_move {
            self.word_selection_target(index, from.byte, right)?
        } else if document_edge {
            let mut group = self.selection.group_paragraphs(paragraph.group);
            let target = if forward {
                group.next_back()?
            } else {
                group.next()?
            };
            (target, document_edge_caret(target, forward))
        } else {
            match key_name {
                "ArrowLeft" | "ArrowRight" if !line_edge => {
                    self.horizontal_selection_target(index, from, forward, key.modifiers.shift())?
                }
                "ArrowUp" | "ArrowDown" => {
                    let (next, caret, goal) =
                        self.vertical_selection_target(index, from, forward)?;
                    column = Some(goal);
                    (next, caret)
                }
                "Home" | "End" | "ArrowLeft" | "ArrowRight" => {
                    let [_, top, _, bottom] = paragraph.keyboard_caret_rect(from)?;
                    let line = paragraph.layout.line_range_at((top + bottom) * 0.5)?;
                    let forward = if line_edge {
                        let text = paragraph.text.get(line.clone())?;
                        forward
                            != (unicode_bidi::get_base_direction(text)
                                == unicode_bidi::Direction::Rtl)
                    } else {
                        forward
                    };
                    let byte = if forward {
                        line.start
                            + paragraph
                                .text
                                .get(line.clone())?
                                .trim_end_matches(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'])
                                .len()
                    } else {
                        line.start
                    };
                    (
                        paragraph,
                        VisualCaret {
                            byte,
                            upstream: forward,
                        },
                    )
                }
                _ => return None,
            }
        };
        self.modal_allows(engine, target.entity).then_some((
            Endpoint {
                entity: target.entity,
                byte: caret.byte,
            },
            caret,
            column,
        ))
    }

    fn word_selection_target(
        &self,
        index: usize,
        byte: usize,
        right: bool,
    ) -> Option<(&Paragraph, VisualCaret)> {
        let paragraph = &self.selection.paragraphs[index];
        if byte == if right { paragraph.text.len() } else { 0 }
            && let Some(next) = self.selection.neighbor(index, right)
        {
            return Some((next, document_edge_caret(next, !right)));
        }
        let byte = plico::visual_word_boundary(&paragraph.text, byte, right)?;
        Some((
            paragraph,
            VisualCaret {
                byte,
                upstream: false,
            },
        ))
    }

    fn horizontal_selection_target(
        &self,
        index: usize,
        from: VisualCaret,
        forward: bool,
        extend: bool,
    ) -> Option<(&Paragraph, VisualCaret)> {
        let paragraph = &self.selection.paragraphs[index];
        if !extend
            && let Some((first, last)) = self.selection.ordered_endpoints().filter(|(a, b)| a != b)
        {
            let (index, byte) = if forward { last } else { first };
            return Some((
                &self.selection.paragraphs[index],
                VisualCaret {
                    byte,
                    upstream: forward,
                },
            ));
        }
        if let Some((caret, _)) = paragraph.visual_carets().step(from, forward) {
            return Some((paragraph, caret));
        }
        if paragraph.visual_carets().caret_rect(from).is_none() {
            let graphemes = paragraph.text.grapheme_indices(true).map(|(byte, _)| byte);
            let byte = if forward {
                graphemes
                    .chain([paragraph.text.len()])
                    .find(|&byte| byte > from.byte)
            } else {
                graphemes.take_while(|&byte| byte < from.byte).last()
            };
            if let Some(byte) = byte {
                return Some((
                    paragraph,
                    VisualCaret {
                        byte,
                        upstream: forward,
                    },
                ));
            }
        }
        if let Some(next) = self.selection.neighbor(index, forward) {
            return Some((next, document_edge_caret(next, !forward)));
        }
        Some((paragraph, from))
    }

    fn vertical_selection_target(
        &self,
        index: usize,
        from: VisualCaret,
        forward: bool,
    ) -> Option<(&Paragraph, VisualCaret, f32)> {
        let paragraph = &self.selection.paragraphs[index];
        let origin = self
            .placed
            .get(*self.placed_indices.get(&paragraph.node)?)?
            .content_origin;
        let [x, top, _, bottom] = paragraph.keyboard_caret_rect(from)?;
        let goal = self.selection.keyboard.column.unwrap_or(origin[0] + x);
        let y = if forward { bottom + 0.01 } else { top - 0.01 };
        let (target, y) = if y >= 0. && y < paragraph.layout.metrics().height {
            (paragraph, y)
        } else if let Some(next) = self.selection.neighbor(index, forward) {
            (
                next,
                if forward {
                    0.
                } else {
                    (next.layout.metrics().height - 0.01).max(0.)
                },
            )
        } else {
            return Some((paragraph, document_edge_caret(paragraph, forward), goal));
        };
        let target_x = self
            .placed
            .get(*self.placed_indices.get(&target.node)?)?
            .content_origin[0];
        let byte = grapheme_floor(&target.text, target.layout.hit_test(goal - target_x, y));
        Some((
            target,
            VisualCaret {
                byte,
                upstream: target
                    .layout
                    .line_range_at(y)
                    .is_some_and(|line| byte == line.end),
            },
            goal,
        ))
    }

    pub(crate) fn text_selection_reveal_bounds(&self, target: Entity) -> Option<[f32; 4]> {
        let endpoint = self
            .selection
            .keyboard
            .reveal
            .filter(|p| p.entity == target)?;
        let paragraph = self.selection.paragraph(endpoint.entity)?;
        let [x, y] = self
            .placed
            .get(*self.placed_indices.get(&paragraph.node)?)?
            .content_origin;
        let [left, top, right, bottom] =
            paragraph.keyboard_caret_rect(self.selection.keyboard.caret)?;
        Some([x + left, y + top, x + right, y + bottom])
    }

    pub(crate) fn clear_text_selection_reveal(&mut self) {
        self.selection.keyboard.reveal = None;
    }
}

fn document_edge_caret(paragraph: &Paragraph, end: bool) -> VisualCaret {
    VisualCaret {
        byte: if end { paragraph.text.len() } else { 0 },
        upstream: end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::prelude::*;
    use plico_renderer::{FrameSource, PointerButton, PointerEvent};

    struct Document;

    impl HostView for Document {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(240)
                .height(64)
                .scroll_y(true)
                .selectable(true)
                + |cx| {
                    text(cx, "abcdefg").height(24).shrink(0.);
                    column(cx).selectable(true).shrink(0.)
                        + |cx| {
                            text(cx, "nested").height(24).shrink(0.);
                        };
                    text(cx, "x").height(24).shrink(0.);
                    text(cx, "abcdefg").height(24).shrink(0.);
                    text(cx, "e\u{301}!").height(24).shrink(0.);
                };
        }
    }

    #[test]
    fn word_arrows_share_editor_boundaries_and_honor_reading_direction() {
        struct Words;
        impl HostView for Words {
            #[component]
            fn show(&mut self, cx: &mut UiContext) {
                column(cx).selectable(true)
                    + |cx| {
                        text(cx, "one_two, e\u{301} 中語");
                        column(cx).selectable(true)
                            + |cx| {
                                text(cx, "nested");
                            };
                        text(cx, "אבג דהו");
                    };
            }
        }
        let mut source = Source::new(Words);
        source.build_frame(&mut TextContext::new(), 280, 160);
        let first = source.adapter.selection.paragraphs[0].entity;
        let last = source.adapter.selection.paragraphs[2].entity;
        let start = Endpoint {
            entity: first,
            byte: 0,
        };
        source.adapter.selection.anchor = Some(start);
        source.adapter.selection.head = Some(start);
        let by_word = if cfg!(target_os = "macos") {
            Modifiers::ALT
        } else {
            Modifiers::CONTROL
        };
        for expected in [
            "one_two",
            "one_two, e\u{301}",
            "one_two, e\u{301} 中",
            "one_two, e\u{301} 中語",
        ] {
            let response = source.handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "ArrowRight",
                by_word | Modifiers::SHIFT,
            )));
            assert!(response.handled);
            assert_eq!(source.selected_text().as_deref(), Some(expected));
        }
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    "ArrowRight",
                    by_word | Modifiers::SHIFT
                )))
                .handled
        );
        assert!(
            source.adapter.selection.head
                == Some(Endpoint {
                    entity: last,
                    byte: 0
                })
        );

        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    "End",
                    Modifiers::CONTROL
                )))
                .handled
        );
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    "ArrowRight",
                    by_word | Modifiers::SHIFT
                )))
                .handled
        );
        assert_eq!(source.selected_text().as_deref(), Some("דהו"));
    }

    #[test]
    fn arrows_keep_the_caret_column_skip_nested_scopes_and_reveal_the_target() {
        let mut source = Source::new(Document);
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let mut frame = |s: &mut Source<Document>| {
            s.render_frame(&mut scene, &mut text, (280, 160), 1.)
                .unwrap();
        };
        frame(&mut source);
        let first = &source.adapter.selection.paragraphs[0];
        let [x, top, _, bottom] = first.layout.caret_rect(5).unwrap();
        let node = &source.adapter.placed[first.placed_index];
        let [left, y] = node.content_origin;
        let position = Point {
            x: f64::from(left + x) + 0.1,
            y: f64::from(y + (top + bottom) * 0.5),
        };
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            assert!(
                source
                    .handle_event(UiEvent::Pointer(PointerEvent {
                        phase,
                        position,
                        button: Some(PointerButton::Primary),
                        buttons: u32::from(phase == PointerPhase::Down),
                        modifiers: Modifiers::empty(),
                        properties: Default::default(),
                    }))
                    .handled
            );
        }
        let press = |s: &mut Source<Document>, name, modifiers| {
            assert!(
                s.handle_event(UiEvent::Key(KeyEvent::logical(
                    KeyPhase::Down,
                    name,
                    modifiers
                )))
                .handled
            );
        };
        let id = |s: &Source<Document>, index: usize| s.adapter.selection.paragraphs[index].entity;
        assert_eq!(source.adapter.selection.head.unwrap().byte, 5);
        press(&mut source, "ArrowDown", Modifiers::SHIFT);
        assert!(
            source.adapter.selection.head
                == Some(Endpoint {
                    entity: id(&source, 2),
                    byte: 1
                })
        );
        press(&mut source, "ArrowDown", Modifiers::SHIFT);
        assert!(
            source.adapter.selection.head
                == Some(Endpoint {
                    entity: id(&source, 3),
                    byte: 5
                })
        );
        assert_eq!(source.selected_text().as_deref(), Some("fg\n\nx\n\nabcde"));
        frame(&mut source);
        assert!(
            source
                .adapter
                .scroll_offsets
                .values()
                .any(|offset| offset[1] > 0.)
        );

        press(&mut source, "End", Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(
            source.selected_text().as_deref(),
            Some("fg\n\nx\n\nabcdefg\n\ne\u{301}!")
        );
        press(&mut source, "ArrowRight", Modifiers::empty());
        assert!(source.selected_text().is_none());
        press(&mut source, "ArrowLeft", Modifiers::SHIFT);
        assert_eq!(source.selected_text().as_deref(), Some("!"));
        press(&mut source, "ArrowLeft", Modifiers::SHIFT);
        assert_eq!(source.selected_text().as_deref(), Some("e\u{301}!"));

        press(&mut source, "Home", Modifiers::CONTROL);
        press(&mut source, "End", Modifiers::empty());
        assert!(
            source.adapter.selection.head
                == Some(Endpoint {
                    entity: id(&source, 0),
                    byte: 7
                })
        );
        press(&mut source, "ArrowRight", Modifiers::SHIFT);
        assert!(
            source.adapter.selection.head
                == Some(Endpoint {
                    entity: id(&source, 2),
                    byte: 0
                })
        );
    }
}
