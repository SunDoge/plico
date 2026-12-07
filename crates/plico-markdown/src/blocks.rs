// Container structure and heading traversal follow MyGO ui/markdown/view.go.
use super::{
    Block, BlockKind, Inline, TaskChange, alert, anchor, footnotes, link::Policy, options, table,
    task::Marker,
};
use plico::{Align, Color, prelude::*};
use pulldown_cmark::{Event, OffsetIter, Parser, Tag};
use std::{iter::Peekable, ops::Range, time::Duration};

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
const BLOCK_GAP: f32 = FONT as f32 * 0.75;
const ITEM_GAP: f32 = FONT as f32 * 0.25;

pub(super) struct View<'source, 'links, 'tasks> {
    pub now: Duration,
    pub open_end: Option<usize>,
    pub reduced_motion: bool,
    pub anchor: Option<anchor::Target>,
    pub links: Policy<'links>,
    pub source: &'source str,
    pub on_task: Option<&'tasks mut dyn FnMut(TaskChange)>,
    pub fading: bool,
    pub body_font: u16,
}

impl View<'_, '_, '_> {
    pub(super) fn show(&mut self, cx: &mut UiContext, blocks: &[Block]) {
        self.blocks(cx, blocks, 0, Color::Foreground, None);
        if !self.source.contains("[^") {
            return;
        }
        let notes = footnotes::definitions(blocks);
        if !notes.is_empty() {
            self.body_font = (FONT as f32 * 0.875).round() as u16;
            column(cx).gap(4.).width_percent(100.).children(|cx| {
                separator(cx);
                for (index, note) in notes.into_iter().enumerate() {
                    cx.keyed(note.source.start, |cx| {
                        row(cx)
                            .width_percent(100.)
                            .align(Align::Start)
                            .children(|cx| {
                                self.reveal(cx, note);
                                text(cx, format!("{}.", index + 1))
                                    .unselectable()
                                    .width(FONT as f32 * 1.6)
                                    .shrink(0.)
                                    .font_size(self.body_font)
                                    .color(Color::Muted);
                                column(cx)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(BLOCK_GAP)
                                    .children(|cx| {
                                        self.blocks(cx, &note.children, 0, Color::Muted, Some(1.));
                                    });
                            });
                    });
                }
            });
        }
    }

    fn blocks(
        &mut self,
        cx: &mut UiContext,
        blocks: &[Block],
        depth: usize,
        color: Color,
        parent_alpha: Option<f32>,
    ) {
        for block in blocks {
            if block.kind == BlockKind::Footnote {
                continue;
            }
            cx.keyed(block.source.start, |cx| {
                let alpha = parent_alpha.unwrap_or_else(|| self.alpha(block));
                self.block(cx, block, depth, color, alpha);
            });
        }
    }

    fn alpha(&mut self, block: &Block) -> f32 {
        let alpha = if self.reduced_motion {
            1.
        } else {
            (self.now.saturating_sub(block.appeared).as_secs_f32() / 0.24).clamp(0., 1.)
        };
        self.fading |= alpha < 1.;
        alpha
    }

    fn block(&mut self, cx: &mut UiContext, block: &Block, depth: usize, color: Color, alpha: f32) {
        if let Some(list) = block.list {
            self.list(cx, block, list, depth, color, alpha);
            return;
        }
        if let Some(table) = &block.table {
            table::show(
                cx,
                table,
                self.open_end == Some(block.source.end),
                alpha,
                self.links,
                self.anchor == Some(block.into()),
            );
            return;
        }
        match block.kind {
            BlockKind::Quote => self.quote(cx, block, depth, color, alpha),
            BlockKind::Rule => {
                column(cx).width_percent(100.).children(|cx| {
                    self.reveal(cx, block);
                    separator(cx);
                });
            }
            _ => self.text_block(cx, block, color, alpha),
        }
    }

    fn quote(&mut self, cx: &mut UiContext, block: &Block, depth: usize, color: Color, alpha: f32) {
        let alert = block
            .alert
            .filter(|alert| !alert.marker_only || self.open_end == Some(block.source.end));
        let accent = alert.map_or(Color::Border, |alert| {
            alert.kind.color(cx.theme().is_dark())
        });
        row(cx)
            .align(Align::Stretch)
            .gap(FONT as f32 * 0.85)
            .width_percent(100.)
            .opacity(alpha)
            .children(|cx| {
                self.reveal(cx, block);
                column(cx).width(3.).shrink(0.).background(accent).end();
                column(cx)
                    .grow(1.)
                    .min_width(0.)
                    .gap(if alert.is_some() {
                        FONT as f32 * 0.5
                    } else {
                        BLOCK_GAP
                    })
                    .children(|cx| {
                        if let Some(alert) = alert {
                            row(cx)
                                .align(Align::Center)
                                .gap(FONT as f32 * 0.5)
                                .children(|cx| {
                                    icon(cx, alert.kind.icon()).size(16., 16.).color(accent);
                                    text(cx, alert.kind.title())
                                        .unselectable()
                                        .font_size(FONT)
                                        .weight(600)
                                        .color(accent);
                                });
                            if !alert.marker_only {
                                column(cx).gap(BLOCK_GAP).children(|cx| {
                                    self.blocks(cx, &block.children, depth, color, Some(1.));
                                });
                            }
                        } else {
                            self.blocks(cx, &block.children, depth, Color::Muted, Some(1.));
                        }
                    });
            });
    }

    fn list(
        &mut self,
        cx: &mut UiContext,
        block: &Block,
        list: List,
        depth: usize,
        color: Color,
        alpha: f32,
    ) {
        let gutter = list.start.map_or(FONT as f32 * 1.6, |first| {
            let last = first.saturating_add(block.children.len().saturating_sub(1) as u64);
            let digits = last.checked_ilog10().unwrap_or(0) + 2;
            (FONT as f32 * 1.6).max(FONT as f32 * (digits as f32 * 0.66 + 0.5))
        });
        column(cx)
            .width_percent(100.)
            .gap(if list.tight { ITEM_GAP } else { BLOCK_GAP })
            .opacity(alpha)
            .aria_list()
            .children(|cx| {
                self.reveal(cx, block);
                for (index, item) in block.children.iter().enumerate() {
                    cx.keyed(item.source.start, |cx| {
                        row(cx)
                            .align(Align::Start)
                            .width_percent(100.)
                            .aria_list_item()
                            .children(|cx| {
                                self.reveal(cx, item);
                                if let Some(task) = item.task {
                                    let label = item
                                        .children
                                        .first()
                                        .map_or("", |child| child.text.as_str());
                                    self.task_marker(cx, label, task, gutter);
                                } else {
                                    let marker = match list.start {
                                        Some(first) => format!(
                                            "{}{}",
                                            first.saturating_add(index as u64),
                                            list.delimiter
                                        ),
                                        None => ["•", "◦", "▪"][depth.min(2)].into(),
                                    };
                                    text(cx, marker)
                                        .unselectable()
                                        .width(gutter)
                                        .shrink(0.)
                                        .font_size(FONT)
                                        .color(Color::Muted);
                                }
                                column(cx)
                                    .grow(1.)
                                    .min_width(0.)
                                    .gap(BLOCK_GAP)
                                    .children(|cx| {
                                        self.blocks(cx, &item.children, depth + 1, color, Some(1.));
                                    });
                            });
                    });
                }
            });
    }

    fn reveal(&self, cx: &mut UiContext, block: &Block) {
        if self.anchor == Some(block.into()) {
            cx.scroll_into_view();
        }
    }

    fn task_marker(&mut self, cx: &mut UiContext, label: &str, task: Marker, gutter: f32) {
        let size = FONT as f32 * 0.95;
        // Center against the first line using MyGO's task-marker top inset.
        let top = ((FONT as f32 * 1.5 * 1.2 - size) / 2. - 1.).max(0.);
        column(cx)
            .width(gutter)
            .shrink(0.)
            .align(Align::Start)
            .padding_top(top)
            .children(|cx| {
                let activated = checkbox_indicator(cx, label, task.checked, size)
                    .read_only(self.on_task.is_none())
                    .clicked();
                if activated && let Some(on_task) = &mut self.on_task {
                    on_task(TaskChange::new(self.source, task));
                    cx.request_rebuild();
                }
            });
    }

    fn text_block(&mut self, cx: &mut UiContext, block: &Block, color: Color, alpha: f32) {
        let (size, weight) = match block.kind {
            BlockKind::Heading(level) => {
                let i = usize::from(level.saturating_sub(1)).min(5);
                let size = [1.6, 1.35, 1.15, 1., 0.95, 0.9][i];
                (
                    (FONT as f32 * size).round() as u16,
                    [700, 650, 600, 600, 600, 600][i],
                )
            }
            _ => (self.body_font, 400),
        };
        let code = block.kind == BlockKind::Code;
        column(cx)
            .width_percent(100.)
            .padding(if code { 14 } else { 0 })
            .background(if code { Color::Panel } else { Color::Surface })
            .radius(10.)
            .opacity(alpha)
            .children(|cx| {
                self.reveal(cx, block);
                let label = text(cx, &block.text)
                    .width_percent(100.)
                    .spans(&block.spans)
                    .inline_links(self.links.active(&block.links))
                    .font_size(size)
                    .weight(weight)
                    .color(color);
                if let BlockKind::Heading(level) = block.kind {
                    label.aria_heading(level);
                }
            });
    }
}
