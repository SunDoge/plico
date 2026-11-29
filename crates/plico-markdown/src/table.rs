// Table structure and styling follow MyGO ui/markdown/table.go and theme.go.
use super::{Block, BlockKind, Inline, footnotes, link::Policy};
use plico::{Align, Color, GridTemplate, Length, TableRole, Track, prelude::*};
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

const FONT: u16 = 15;
const PAD_X: f32 = FONT as f32 * 0.6;
const PAD_Y: f32 = FONT as f32 * 0.4;
const MAX_CELL: f32 = FONT as f32 * 24. + PAD_X * 2.;

pub(super) fn show(
    cx: &mut UiContext<'_>,
    table: &Table,
    open: bool,
    alpha: f32,
    links: Policy<'_>,
    reveal: bool,
) {
    if table.alignments.len() > GridTemplate::MAX_TRACKS {
        show_fixed_columns(cx, table, alpha, links, reveal);
        return;
    }
    let widths = cx.state(Vec::<f32>::new);
    let baseline = if open { widths.get() } else { Vec::new() };
    let mut observed = vec![0.; table.alignments.len()];
    let header = cx.theme().blend(Color::Surface, Color::Foreground, 0.04);
    // A retained horizontal viewport keeps the natural table width without
    // widening its document. The single grid shares intrinsic tracks for every row.
    row(cx)
        .width_percent(100.)
        .min_width(0.)
        .scroll_x(true)
        .opacity(alpha)
        .children(|cx| {
            if reveal {
                cx.scroll_into_view();
            }
            grid(cx)
                .align_self(Align::Start)
                .justify_items(Align::Stretch)
                .shrink(0.)
                .background(Color::Border)
                .border(1., Color::Border)
                .radius(FONT as f32 * 0.3)
                .clip(true)
                .gap(1.)
                .aria_table_dimensions(table.rows.len(), table.alignments.len())
                .grid_columns(
                    table
                        .alignments
                        .iter()
                        .map(|_| Track::FitContent(Length::Px(MAX_CELL))),
                )
                .children(|cx| {
                    for (row_index, row) in table.rows.iter().enumerate() {
                        cx.keyed(row.source.start, |cx| {
                            column(cx).aria_grid_row(row_index).end();
                            for (index, cell) in row.cells.iter().enumerate() {
                                cx.keyed(index, |cx| {
                                    let minimum = baseline.get(index).copied().unwrap_or_default();
                                    column(cx)
                                        .min_width(minimum)
                                        .max_width(MAX_CELL)
                                        .aria_label(&cell.text)
                                        .aria_table_row_index(row_index)
                                        .aria_table_column_index(index)
                                        .padding_x(PAD_X)
                                        .padding_y(PAD_Y)
                                        .background(if row.header {
                                            header
                                        } else {
                                            Color::Surface
                                        })
                                        .aria_table_role(if row.header {
                                            TableRole::ColumnHeader
                                        } else {
                                            TableRole::Cell
                                        })
                                        .children(|cx| {
                                            if open
                                                && row.header
                                                && let Some([width, _]) = cx.layout_size()
                                            {
                                                observed[index] = width.min(MAX_CELL).max(minimum);
                                            }
                                            show_cell_text(
                                                cx,
                                                cell,
                                                row.header,
                                                table.alignments[index],
                                                links,
                                            );
                                        });
                                });
                            }
                        });
                    }
                });
        });
    if open && observed.iter().any(|width| *width > 0.) && observed != baseline {
        widths.set(observed);
    } else if !open && !widths.get().is_empty() {
        widths.set(Vec::new());
    }
}

fn show_cell_text(
    cx: &mut UiContext<'_>,
    cell: &Block,
    header: bool,
    align: Align,
    links: Policy<'_>,
) {
    if !cell.text.is_empty() {
        text(cx, &cell.text)
            .min_width(0.)
            .spans(&cell.spans)
            .inline_links(links.active(&cell.links))
            .font_size(FONT)
            .weight(if header { 700 } else { 400 })
            .text_align(align);
    }
}

// Very wide documents can exceed the declarative grid's track budget. Keep
// every cell selectable in the same row order with capped, fixed columns.
fn show_fixed_columns(
    cx: &mut UiContext<'_>,
    table: &Table,
    alpha: f32,
    links: Policy<'_>,
    reveal: bool,
) {
    let header = cx.theme().blend(Color::Surface, Color::Foreground, 0.04);
    row(cx)
        .width_percent(100.)
        .min_width(0.)
        .scroll_x(true)
        .opacity(alpha)
        .children(|cx| {
            if reveal {
                cx.scroll_into_view();
            }
            column(cx)
                .shrink(0.)
                .border(1., Color::Border)
                .background(Color::Border)
                .radius(FONT as f32 * 0.3)
                .clip(true)
                .gap(1.)
                .aria_table_dimensions(table.rows.len(), table.alignments.len())
                .children(|cx| {
                    for (row_index, line) in table.rows.iter().enumerate() {
                        cx.keyed(line.source.start, |cx| {
                            row(cx)
                                .gap(1.)
                                .aria_table_role(TableRole::Row)
                                .aria_table_row_index(row_index)
                                .children(|cx| {
                                    for (index, cell) in line.cells.iter().enumerate() {
                                        cx.keyed(index, |cx| {
                                            column(cx)
                                                .width(MAX_CELL)
                                                .aria_label(&cell.text)
                                                .aria_table_row_index(row_index)
                                                .aria_table_column_index(index)
                                                .shrink(0.)
                                                .padding_x(PAD_X)
                                                .padding_y(PAD_Y)
                                                .background(if line.header {
                                                    header
                                                } else {
                                                    Color::Surface
                                                })
                                                .aria_table_role(if line.header {
                                                    TableRole::ColumnHeader
                                                } else {
                                                    TableRole::Cell
                                                })
                                                .children(|cx| {
                                                    show_cell_text(
                                                        cx,
                                                        cell,
                                                        line.header,
                                                        table.alignments[index],
                                                        links,
                                                    )
                                                });
                                        });
                                    }
                                });
                        });
                    }
                });
        });
}
