//! Retained presentation of source comparison, sharing the document and review model.

use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, LazyLock},
};

use plico::Color;
use plico_tree::{
    prelude::*,
    widgets::{VariableVirtualListOptions, variable_virtual_list_with_options},
};

mod inline;
mod selection;
pub use inline::{InlineEditor, inline_editor};
use selection::GutterInput;

use super::{
    Annotations, DiffAnnotation, DiffIndicators, DiffLayout, DiffReviewAction, DiffReviewRequest,
    DiffSide, DiffState, DiffViewResponse, Expand, Line, Row, inline_spans, visible_line,
};

const ROW_HEIGHT: f32 = 22.;
static CODE_FONT: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("monospace"));

/// Show a bounded, virtualized comparison of two source documents.

pub fn diff_view(ui: &mut Ui<'_>, state: &mut DiffState, height: f32) -> DiffViewResponse {
    diff_view_with_annotations(ui, state, height, &[], |_, _| {})
}

/// Display one comparison with an editor covering its new-side source rows.

pub fn editable_diff_view(
    ui: &mut Ui<'_>,
    state: &mut DiffState,
    editor: &InlineEditor,
    height: f32,
) -> DiffViewResponse {
    show_diff(ui, state, height, Some(editor), &[], |_, _| {})
}

/// Show a comparison with application-provided content beneath expanded source rows.

#[rustfmt::skip]
pub fn diff_view_with_annotations(
    ui: &mut Ui<'_>,
    state: &mut DiffState,
    height: f32,
    annotations: &[DiffAnnotation],
    annotation: impl FnMut(&mut Ui<'_>, &DiffAnnotation),
) -> DiffViewResponse {
    show_diff(ui, state, height, None, annotations, annotation)
}

#[rustfmt::skip]
fn show_diff(
    ui: &mut Ui<'_>,
    state: &mut DiffState,
    height: f32,
    editor: Option<&InlineEditor>,
    annotations: &[DiffAnnotation],
    mut annotation: impl FnMut(&mut Ui<'_>, &DiffAnnotation),
) -> DiffViewResponse {
    state.refresh_document();
    state.prepare();
    if let Some(live) = &state.live
        && live.pending.is_some()
    {
        let delay = if live.comparisons.has_wake_callback() { 100 } else { 32 };
        ui.request_rebuild_at(ui.now() + std::time::Duration::from_millis(delay));
    }
    let caret = editor.and_then(|editor| editor.reveal(state));
    let annotations = Annotations::new(annotations);
    let mut response = DiffViewResponse {
        rendered: 0..0,
        row_count: state.row_count(),
        review: None,
        selection_changed: false,
    };
    let mut expansion = None;
    let gutter = ui.local(
        || (None, Rc::new(Cell::new([super::Sideways::default(); 2]))),
        |(list, measured), ui| {
            if editor.is_none() && !state.wrap {
                state.update_horizontal_measurements(measured.get());
            }
            let has_bars = inline::has_horizontal_bars(state);
            if has_bars && let Some(node) = *list {
                for (cross, delta) in ui.take_cross_scroll(node) {
                    let pane = state.pane(usize::from(cross >= 0.5));
                    state.horizontal_pan(pane, delta);
                }
            }
            let bar_height = if has_bars { 12. } else { 0. };
            let viewport = (height - bar_height).max(ROW_HEIGHT);
            let (mut gutter, scroll_by) = GutterInput::viewport(ui, state, *list);
            column().width_full().show(ui, |ui| {
                if state.hunk_actions {
                    response.review = review(ui, state);
                } else if state.comparing() {
                    text("Comparing…").color(Color::Muted).show(ui);
                }
                let active = state.active_hunk().and_then(|index| state.hunk_rows.get(index));
                let reveal = std::mem::take(&mut state.reveal_hunk).then(|| active.map(|rows| rows.start)).flatten();
                let options = VariableVirtualListOptions {
                    reveal: reveal.or(caret.map(|(row, _)| row)),
                    reveal_region: if reveal.is_none() { caret.and_then(|(_, region)| region) } else { None },
                    generation: state.row_generation ^ u64::from(state.wrap),
                    track_cross_scroll: has_bars,
                    keep_row: state.line_drag.map(|drag| drag.row),
                    scroll_by,
                    snap: Default::default(),
                };
                let mut source_cells = SourceCells {
                    editable: editor.is_some(),
                    observed: Vec::new(),
                };
                let (node, rendered) = column().width_full().show(ui, |ui| {
                    let (node, rendered) = variable_virtual_list_with_options(
                        ui,
                        response.row_count,
                        ROW_HEIGHT,
                        viewport,
                        |index| state.row(index).key(),
                        options,
                        |ui, index| {
                            let entry = state.row(index);
                            if let Row::Gap { hunk, count } = entry {
                                let last = hunk == state.document.hunks().len();
                                if let Some(direction) = gap(ui, count, hunk == 0, last,
                                    state.expansion_lines.max(1)) {
                                    expansion = Some((hunk, direction));
                                }
                            } else {
                                let highlighted = state.hunk_actions
                                    && active.is_some_and(|rows| rows.contains(&index));
                                gutter.row(index);
                                source_row(ui, state, entry, highlighted, &mut gutter, &mut source_cells);
                                let [old, new] = annotations.at(entry);
                                if !old.is_empty() || !new.is_empty() {
                                    row().width_full().gap(1.).show(ui, |ui| {
                                        if state.layout == DiffLayout::Split {
                                            annotation_column(ui, Some(DiffSide::Old), old.iter(), &mut annotation);
                                            annotation_column(ui, Some(DiffSide::New), new.iter(), &mut annotation);
                                        } else if old.is_empty() || new.is_empty() {
                                            annotation_column(ui, None, old.iter().chain(new), &mut annotation);
                                        } else {
                                            let mut notes =
                                                old.iter().chain(new).collect::<Vec<_>>();
                                            notes.sort_unstable_by_key(|(order, _)| *order);
                                            annotation_column(ui, None, notes, &mut annotation);
                                        }
                                    });
                                }
                            }
                        },
                    );
                    if let Some(editor) = editor {
                        editor.show(ui, node, source_cells.observed, viewport);
                    } else if !source_cells.observed.is_empty() {
                        let measured = measured.clone();
                        ui.observe_layout(move |rect| {
                            inline::measure_horizontal(&source_cells.observed, &measured, rect)
                        });
                    }
                    (node, rendered)
                }).inner;
                if has_bars {
                    inline::horizontal_bars(ui, state, bar_height);
                }
                *list = Some(node);
                response.rendered = rendered;
            });
            gutter
        },
    );
    if let Some((hunk, direction)) = expansion {
        state.expand_gap(hunk, direction);
        ui.request_rebuild();
    }
    response.selection_changed = gutter.apply(state);
    if response.selection_changed {
        ui.request_rebuild();
    }
    response
}

#[rustfmt::skip]
fn review(ui: &mut Ui<'_>, state: &mut DiffState) -> Option<DiffReviewRequest> {
    row().width_full().padding(6.).gap(6.).align(Align::Center).wrap(true).background(Color::Panel).show(ui, |ui| {
        let count = state.document.hunks().len();
        let active = state.active_hunk();
        let previous = active.and_then(|i| i.checked_sub(1));
        let next = active.filter(|&i| i + 1 < count).map(|i| i + 1);
        if button("Previous change").ghost().disabled(previous.is_none()).show(ui).clicked()
            && let Some(index) = previous
        {
            state.go_to_hunk(index);
        }
        if button("Next change").ghost().disabled(next.is_none()).show(ui).clicked()
            && let Some(index) = next
        {
            state.go_to_hunk(index);
        }
        let active = state.active_hunk();
        let status = active.map_or_else(
            || {
                if state.comparing() { "Comparing…" } else { "No changes" }.to_owned()
            },
            |i| format!("{} of {count}", i + 1),
        );
        text(status).color(Color::Muted).grow(1.).show(ui);
        let keep = button("Keep").disabled(active.is_none()).show(ui).clicked();
        let revert = button("Revert").disabled(active.is_none()).show(ui).clicked();
        let action = if keep {
            DiffReviewAction::Keep
        } else if revert {
            DiffReviewAction::Revert
        } else {
            return None;
        };
        state.review_request(active?, action)
    }).inner
}

#[rustfmt::skip]
fn gap(ui: &mut Ui<'_>, count: usize, first: bool, last: bool, step: usize) -> Option<Expand> {
    row().width_full().height(32.).padding_x(6.).gap(4.).align(Align::Center).background(Color::Control).show(ui, |ui| {
        let mut expansion = None;
        if count > step {
            if !first && button("Expand down").ghost().show(ui).clicked() {
                expansion = Some(Expand::After);
            }
            if !last && button("Expand up").ghost().show(ui).clicked() {
                expansion = Some(Expand::Before);
            }
        }
        if button(format!("{count} unchanged lines")).ghost().show(ui).clicked() {
            expansion = Some(Expand::All);
        }
        expansion
    }).inner
}

#[rustfmt::skip]
fn annotation_column<'a, 'b>(
    ui: &mut Ui<'_>,
    side: Option<DiffSide>,
    entries: impl IntoIterator<Item = &'a (usize, &'b DiffAnnotation)>,
    annotation: &mut impl FnMut(&mut Ui<'_>, &DiffAnnotation),
) where
    'b: 'a,
{
    column().key(side).width(0.).grow(1.).gap(4.).show(ui, |ui| {
        for (_, note) in entries {
            column().key((note.side, note.key)).width_full().show(ui, |ui| annotation(ui, note));
        }
    });
}

struct SourceCells {
    editable: bool,
    observed: Vec<inline::Cell>,
}

#[rustfmt::skip]
fn source_row(
    ui: &mut Ui<'_>,
    state: &DiffState,
    entry: Row,
    active: bool,
    selection: &mut GutterInput,
    source_cells: &mut SourceCells,
) {
    let (old, new, changed) = super::source_cells(entry);
    let row = row().width_full().min_height(ROW_HEIGHT).align(Align::Stretch);
    let row = if state.wrap { row } else { row.height(ROW_HEIGHT) };
    row.show(ui, |ui| {
        if state.hunk_actions {
            box_().width(2.).shrink(0.).background(if active { Color::Accent } else { Color::Border }).show(ui);
        }
        if state.layout == DiffLayout::Split {
            source_cell(ui, state, DiffSide::Old, old, changed, selection, source_cells);
            box_().width(1.).shrink(0.).background(Color::Border).show(ui);
            source_cell(ui, state, DiffSide::New, new, changed, selection, source_cells);
        } else if matches!(new, Line::Fill) {
            source_cell(ui, state, DiffSide::Old, old, changed, selection, source_cells);
        } else {
            source_cell(ui, state, DiffSide::New, new, changed, selection, source_cells);
        }
    });
}

#[rustfmt::skip]
fn source_cell(
    ui: &mut Ui<'_>,
    state: &DiffState,
    side: DiffSide,
    line: Line<'_>,
    changed: bool,
    selection: &mut GutterInput,
    source_cells: &mut SourceCells,
) {
    let theme = *ui.theme();
    let accent = if side == DiffSide::Old { Color::Danger } else { Color::Success };
    let tone = if theme.is_dark() { 0.20 } else { 0.12 };
    let bg = if changed { theme.blend(Color::Surface, accent, tone) } else { Color::Surface };
    let cell = row().key(side).width(0.).grow(1.).clip(true).align(Align::Center);
    match line {
        Line::Fill => {
            cell.background(Color::Panel).show(ui, |_| {});
        }
        Line::Message(message) => {
            cell.padding_x(10.).background(Color::Surface).show(ui, |ui| {
                text(message).font_size(12.).color(Color::Muted).ellipsis(true).show(ui);
            });
        }
        Line::Source(index, other) => {
            let pane = usize::from(side == DiffSide::New);
            let selected = state.selected_lines().is_some_and(|range| range.contains(side, index));
            let bg = if selected { theme.blend(bg, Color::Accent, 0.18) } else { bg };
            let source = if state.document.line_count(pane) == 0 {
                std::borrow::Cow::Borrowed("")
            } else {
                state.document.line(pane, index)
            };
            let source = visible_line(&source);
            let spans = other.map_or_else(Vec::new, |other| {
                inline_spans(source, visible_line(&state.document.line(1 - pane, other)), state.inline, accent)
            });
            let (cell, response) = cell.background(bg).show_id(ui, |ui| {
                let mut gutter = None;
                if state.line_numbers {
                    let number = (index + 1).to_string();
                    if state.line_selection {
                        let side_label = if side == DiffSide::Old { "Old" } else { "New" };
                        let area = drag_area(format!("{side_label} line {}", index + 1)).activate_on_click()
                            .width(super::gutter_width(state)).height_full().min_height(ROW_HEIGHT).align(Align::End)
                            .justify(Justify::Center).padding_x(6.).shrink(0.);
                        gutter = Some(area.show(ui, |ui| {
                            let color = if selected { Color::Accent } else { Color::Muted };
                            text(number).font_size(12.).color(color).semantic_hidden().show(ui);
                        }));
                    } else {
                        row().width(44.).shrink(0.).justify(Justify::End).padding_x(6.).show(ui, |ui| {
                            text(number).color(Color::Muted).font_size(12.).show(ui);
                        });
                    }
                }
                if changed && state.indicators != DiffIndicators::None {
                    if state.indicators == DiffIndicators::Bars {
                        box_().width(3.).height(ROW_HEIGHT - 4.).shrink(0.).background(accent).show(ui);
                    } else {
                        text(if side == DiffSide::Old { "−" } else { "+" }).font_size(12.).color(accent).show(ui);
                    }
                }
                let edit = source_cells.editable && side == DiffSide::New;
                let font = if source_cells.editable { f32::from(crate::projection::FONT) } else { 13. };
                let pane = state.pane(pane);
                let horizontal = if state.wrap { 0. } else { state.horizontal[pane].offset };
                let (text_cell, content) = row().width(0.).grow(1.).clip(true).padding_x(7.).show_id(ui, |ui| {
                    let label = text(source).font_family(CODE_FONT.clone()).font_size(font).spans(&spans);
                    if !state.wrap {
                        let (node, _) = row().shrink(0.).translate(-horizontal, 0.)
                            .show_id(ui, |ui| label.wrap(false).show(ui));
                        Some(node)
                    } else {
                        label.grow(1.).ellipsis(!state.wrap).show(ui);
                        None
                    }
                });
                if edit || !state.wrap {
                    source_cells.observed.push(inline::Cell {
                        node: text_cell,
                        content: content.inner,
                        pane,
                        edit,
                        number: index,
                        background: theme.resolve(bg),
                        foreground: theme.resolve(Color::Foreground),
                        accent: theme.resolve(Color::Accent),
                        wrap: state.wrap,
                        horizontal,
                    });
                }
                gutter
            });
            if let Some(gutter) = response.inner {
                selection.observe(side, index, gutter, ui.rect_of(cell));
            }
        }
    }
}
