// Container structure and heading traversal follow MyGO ui/markdown/view.go.
use super::{Block, BlockKind, Inline, alert, anchor, footnotes, options, table, task::Marker};

use pulldown_cmark::{Event, OffsetIter, Parser, Tag};
use std::{iter::Peekable, ops::Range};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct List {
    pub(super) start: Option<u64>,
    pub(super) delimiter: char,
    pub(super) tight: bool,
}

pub(super) fn parse<'a>(
    source: &'a str,
    offset: usize,
    mut observe: impl FnMut(&Block, &Event<'a>, Range<usize>, usize),
) -> Vec<Block> {
    let mut parser = Blocks {
        events: Parser::new_ext(source, options())
            .into_offset_iter()
            .peekable(),
        source,
        notes: footnotes::Notes::read(source, offset),
        offset,
        observe: &mut observe,
    };
    parser.children(0)
}

struct Blocks<'a, 'observer, F> {
    events: Peekable<OffsetIter<'a>>,
    source: &'a str,
    notes: footnotes::Notes,
    offset: usize,
    observe: &'observer mut F,
}

impl<'a, F: FnMut(&Block, &Event<'a>, Range<usize>, usize)> Blocks<'a, '_, F> {
    fn children(&mut self, depth: usize) -> Vec<Block> {
        let mut blocks = Vec::new();
        while let Some((event, range)) = self.events.peek() {
            let kind = match event {
                Event::End(_) => break,
                Event::Rule => {
                    let range = self.offset + range.start..self.offset + range.end;
                    blocks.push(Block::new(range, BlockKind::Rule));
                    self.events.next();
                    continue;
                }
                Event::Start(tag) => Self::block_kind(tag),
                _ => None,
            };
            if let Some(kind) = kind {
                let (Event::Start(tag), raw) = self.events.next().unwrap() else {
                    unreachable!("peeked a block start");
                };
                blocks.push(self.block(kind, tag, raw, depth));
            } else {
                // Pulldown omits Paragraph tags in a tight list item.
                let raw = range.clone();
                blocks.push(self.leaf(BlockKind::Paragraph, raw, None, None));
            }
        }
        blocks
    }

    fn block_kind(tag: &Tag<'_>) -> Option<BlockKind> {
        Some(match tag {
            Tag::Paragraph | Tag::HtmlBlock => BlockKind::Paragraph,
            Tag::Heading { level, .. } => BlockKind::Heading(*level as u8),
            Tag::CodeBlock(_) => BlockKind::Code,
            Tag::BlockQuote(_) => BlockKind::Quote,
            Tag::List(_) => BlockKind::List,
            Tag::Item => BlockKind::Item,
            Tag::FootnoteDefinition(_) => BlockKind::Footnote,
            Tag::Table(_) => BlockKind::Table,
            _ => return None,
        })
    }

    fn block(&mut self, kind: BlockKind, tag: Tag<'a>, raw: Range<usize>, depth: usize) -> Block {
        match tag {
            Tag::Table(alignments) => table::read(
                &mut self.events,
                self.offset,
                raw,
                alignments,
                &self.notes,
                self.observe,
            ),
            Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::FootnoteDefinition(_) => {
                // Match MyGO's quote/list nesting bound and keep excess markup readable.
                const MAX_DEPTH: usize = 100;
                if depth == MAX_DEPTH || kind == BlockKind::List && depth + 1 == MAX_DEPTH {
                    return self.literal_container(raw);
                }
                let end = tag.to_end();
                let source = self.offset + raw.start..self.offset + raw.end;
                let mut block = Block::new(source, kind);
                if kind == BlockKind::Quote && depth == 0 {
                    self.quote_children(&mut block);
                } else {
                    block.children = self.children(depth + 1);
                }
                if let Some((Event::End(tag), _)) = self.events.next() {
                    debug_assert_eq!(tag, end);
                }
                if let Tag::List(start) = tag {
                    let delimiter = self.source[raw]
                        .trim_start()
                        .chars()
                        .find(|c| !c.is_ascii_digit())
                        .unwrap_or('.');
                    let tight = block
                        .children
                        .iter()
                        .all(|item| item.children.iter().all(|child| !child.paragraph_wrapped));
                    block.list = Some(List {
                        start,
                        delimiter,
                        tight,
                    });
                } else if let Tag::FootnoteDefinition(label) = tag {
                    block.footnote_label = Some(footnotes::key(&label));
                } else if kind == BlockKind::Item {
                    block.task = block.children.first().and_then(|child| child.task);
                }
                block
            }
            _ => self.leaf(kind, raw, Some(tag), None),
        }
    }

    fn quote_children(&mut self, quote: &mut Block) {
        let marker = self.events.peek().and_then(|(event, raw)| {
            matches!(event, Event::Start(Tag::Paragraph))
                .then(|| alert::marker(self.source, raw.clone()))
                .flatten()
        });
        let Some((kind, raw_marker, cutoff)) = marker else {
            quote.children = self.children(1);
            return;
        };

        let (tag, paragraph) = self.events.next().unwrap();
        debug_assert!(matches!(tag, Event::Start(Tag::Paragraph)));
        let first = self.leaf(
            BlockKind::Paragraph,
            paragraph,
            Some(Tag::Paragraph),
            Some(cutoff),
        );
        if !first.text.is_empty() {
            quote.children.push(first);
        }
        quote.children.extend(self.children(1));
        let marker_only = quote
            .children
            .iter()
            .all(|child| child.kind == BlockKind::Footnote);
        quote.alert = Some(alert::Alert {
            kind,
            marker_end: self.offset + cutoff,
            marker_only,
        });
        if marker_only {
            let source = self.offset + raw_marker.start..self.offset + raw_marker.end;
            let mut block = Block::new(source, BlockKind::Paragraph);
            let value = &self.source[raw_marker.clone()];
            block.text.push_str(value);
            (self.observe)(&block, &Event::Text(value.into()), raw_marker, 0);
            quote.children.push(block);
        }
    }

    fn literal_container(&mut self, raw: Range<usize>) -> Block {
        let mut depth = 1;
        for (event, _) in self.events.by_ref() {
            match event {
                Event::Start(_) => depth += 1,
                Event::End(_) => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        let source = self.offset + raw.start..self.offset + raw.end;
        let mut block = Block::new(source, BlockKind::Paragraph);
        let event = Event::Text(self.source[raw.clone()].into());
        let mut inline = Inline::default();
        inline.event(&mut block, &event);
        (self.observe)(&block, &event, raw, 0);
        block
    }

    fn leaf(
        &mut self,
        kind: BlockKind,
        raw: Range<usize>,
        tag: Option<Tag<'a>>,
        skip_prefix: Option<usize>,
    ) -> Block {
        let mut inline = Inline::default();
        let source = self.offset + raw.start..self.offset + raw.end;
        let mut block = Block::new(source, kind);
        block.paragraph_wrapped = matches!(tag, Some(Tag::Paragraph));
        let end = tag.as_ref().map(Tag::to_end);
        if let Some(tag) = tag
            && skip_prefix.is_none()
        {
            (self.observe)(&block, &Event::Start(tag), raw, 0);
        }
        let mut depth = 0;
        while let Some((event, _)) = self.events.peek() {
            if depth == 0 {
                match event {
                    Event::End(tag) if Some(*tag) == end => {
                        self.events.next();
                        break;
                    }
                    Event::End(_) | Event::Rule if end.is_none() => break,
                    Event::Start(tag) if end.is_none() && Self::block_kind(tag).is_some() => break,
                    _ => {}
                }
            }
            let (event, raw) = self.events.next().unwrap();
            if end.is_none() {
                block.source.end = block.source.end.max(self.offset + raw.end);
            }
            match &event {
                Event::Start(_) => depth += 1,
                Event::End(_) => depth -= 1,
                _ => {}
            }
            if let Some(cutoff) = skip_prefix {
                if raw.start < cutoff {
                    continue;
                }
                if block.source.start < self.offset + cutoff {
                    block.source.start = self.offset + raw.start;
                }
            }
            if let Event::TaskListMarker(checked) = event {
                block.task = Some(Marker {
                    byte: self.offset + raw.end - 3,
                    checked,
                });
                continue;
            }
            let before = block.text.len();
            if let Event::FootnoteReference(label) = &event {
                inline.reference(&mut block, label, &self.notes);
            } else {
                inline.event(&mut block, &event);
            }
            (self.observe)(&block, &event, raw, before);
        }
        inline.finish(&mut block);
        if matches!(kind, BlockKind::Heading(_)) {
            block.heading_anchor = Some(anchor::slug(&block.text));
        }
        block
    }
}

pub(super) const FONT: u16 = 15;
