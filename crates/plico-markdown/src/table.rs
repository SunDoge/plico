// Table structure and styling follow MyGO ui/markdown/table.go and theme.go.
use super::{Block, BlockKind, Inline, footnotes};
use plico::Align;
use pulldown_cmark::{Alignment, Event, Tag, TagEnd};
use std::ops::Range;

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub alignments: Vec<Align>,
    pub rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub source: Range<usize>,
    pub header: bool,
    pub cells: Vec<Block>,
}

pub(super) fn read<'a>(
    events: &mut impl Iterator<Item = (Event<'a>, Range<usize>)>,
    offset: usize,
    range: Range<usize>,
    alignments: Vec<Alignment>,
    notes: &footnotes::Notes,
    observe: &mut impl FnMut(&Block, &Event<'a>, Range<usize>, usize),
) -> Block {
    let mut block = Block::new(offset + range.start..offset + range.end, BlockKind::Table);
    let mut table = Table {
        alignments: alignments
            .into_iter()
            .map(|align| match align {
                Alignment::Center => Align::Center,
                Alignment::Right => Align::End,
                Alignment::Left | Alignment::None => Align::Start,
            })
            .collect(),
        rows: Vec::new(),
    };
    let mut cell = None;
    let mut inline = Inline::default();
    for (event, raw) in events {
        let source = offset + raw.start..offset + raw.end;
        match &event {
            Event::Start(Tag::TableHead | Tag::TableRow) => {
                table.rows.push(TableRow {
                    source,
                    header: matches!(event, Event::Start(Tag::TableHead)),
                    cells: Vec::new(),
                });
            }
            Event::Start(Tag::TableCell) => {
                cell = Some(Block::new(source, BlockKind::Paragraph));
                inline = Inline {
                    bold: usize::from(table.rows.last().is_some_and(|row| row.header)),
                    ..Inline::default()
                };
            }
            Event::End(TagEnd::TableCell) => {
                let mut cell = cell.take().unwrap();
                inline.finish(&mut cell);
                table.rows.last_mut().unwrap().cells.push(cell);
            }
            Event::End(TagEnd::Table) => break,
            _ => {
                if let Some(cell) = &mut cell {
                    let before = cell.text.len();
                    if let Event::FootnoteReference(label) = &event {
                        inline.reference(cell, label, notes);
                    } else {
                        inline.event(cell, &event);
                    }
                    observe(cell, &event, raw, before);
                }
            }
        }
    }
    block.table = Some(Box::new(table));
    block
}

pub(super) const FONT: u16 = 15;
pub(super) const PAD_X: f32 = FONT as f32 * 0.6;
pub(super) const PAD_Y: f32 = FONT as f32 * 0.4;
pub(super) const MAX_CELL: f32 = FONT as f32 * 24. + PAD_X * 2.;
