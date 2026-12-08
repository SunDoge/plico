use std::{
    cell::{Cell as SharedCell, RefCell},
    rc::Rc,
};

use plico_renderer::WidgetChanges;
use plico_tree::{NodeId, prelude::*};

use crate::{
    CodeEditor,
    diff::{DiffState, Sideways},
    projection::{EditorProjection, VisibleLine},
};

/// The code editor projected onto the new-side rows of an editable diff view.
pub struct InlineEditor {
    editor: Rc<RefCell<CodeEditor>>,
    projection: EditorProjection,
    measured: Rc<SharedCell<[Sideways; 2]>>,
}

/// Enable inline editing on a comparison created with `DiffState::from_editor`.
pub fn inline_editor(state: &mut DiffState) -> Option<InlineEditor> {
    let (editor, projection) = state.attach_inline_editor()?;
    Some(InlineEditor {
        editor: Rc::new(RefCell::new(editor)),
        projection,
        measured: Rc::new(SharedCell::default()),
    })
}

impl InlineEditor {
    pub(super) fn reveal(&self, state: &mut DiffState) -> Option<(usize, Option<[f32; 2]>)> {
        let mut projection = self.projection.0.lock().unwrap();
        let horizontal = projection.horizontal_request.take();
        let reveal = projection.reveal.take();
        drop(projection);
        if !state.wrap {
            state.update_horizontal_measurements(self.measured.get());
            if let Some(horizontal) = horizontal {
                state.horizontal[1].scroll_to(horizontal);
            }
        }
        let caret = reveal?;
        let row = state.reveal_editor_line(caret.number)?;
        Some((row, caret.region.map(|region| [region.start, region.end])))
    }

    pub(super) fn show(&self, ui: &mut Ui<'_>, list: NodeId, cells: Vec<Cell>, height: f32) {
        let projection = self.projection.clone();
        let measured = self.measured.clone();
        hosted(&self.editor)
            .absolute(0., 0.)
            .width_full()
            .height(height)
            .observe_layout(move |rect| {
                let changes = if measure_horizontal(&cells, &measured, rect) {
                    WidgetChanges::HOST_VIEW
                } else {
                    WidgetChanges::empty()
                };
                let mut projection = projection.0.lock().unwrap();
                let lines = rect(list).into_iter().flat_map(|viewport| {
                    cells
                        .iter()
                        .filter(|cell| cell.edit)
                        .filter_map(move |cell| {
                            let area = rect(cell.node)?;
                            let bounds = area.intersect(viewport);
                            (bounds.width() > 0. && bounds.height() > 0.).then_some(VisibleLine {
                                number: cell.number,
                                bounds: [
                                    bounds.x0 as f32,
                                    bounds.y0 as f32,
                                    bounds.x1 as f32,
                                    bounds.y1 as f32,
                                ],
                                origin: [area.x0 as f32 + 7., area.y0 as f32],
                                size: [(area.width() as f32 - 14.).max(1.), area.height() as f32],
                                row_top: area.y0 as f32,
                                background: cell.background,
                                foreground: cell.foreground,
                                accent: cell.accent,
                                wrap: cell.wrap,
                                horizontal: cell.horizontal,
                            })
                        })
                });
                // Stable layout leaves the cached editor scene intact.
                if lines.clone().eq(projection.lines.iter().copied()) {
                    return changes;
                }
                projection.lines.clear();
                projection.lines.extend(lines);
                changes | WidgetChanges::REDRAW
            })
            .show(ui);
    }
}

pub(super) struct Cell {
    pub node: NodeId,
    pub content: Option<NodeId>,
    pub pane: usize,
    pub edit: bool,
    pub number: usize,
    pub background: u32,
    pub foreground: u32,
    pub accent: u32,
    pub wrap: bool,
    pub horizontal: f32,
}

pub(super) fn measure_horizontal(
    cells: &[Cell],
    measured: &SharedCell<[Sideways; 2]>,
    rect: &dyn Fn(NodeId) -> Option<kurbo::Rect>,
) -> bool {
    let mut measurement = [Sideways::default(); 2];
    for cell in cells {
        if let (Some(node), Some(viewport)) = (cell.content, rect(cell.node)) {
            let pane = &mut measurement[cell.pane];
            pane.viewport = (viewport.width() as f32 - 14.).max(1.);
            if let Some(content) = rect(node) {
                pane.content = pane.content.max(content.width() as f32);
            }
        }
    }
    let previous = measured.replace(measurement);
    (0..2).any(|pane| {
        (measurement[pane].viewport - previous[pane].viewport).abs() >= 0.5
            || measurement[pane].content > previous[pane].content + 0.5
    })
}

pub(super) fn has_horizontal_bars(state: &DiffState) -> bool {
    !state.wrap
        && (state.horizontal[1].limit() > 0.
            || state.layout == crate::DiffLayout::Split && state.horizontal[0].limit() > 0.)
}

#[rustfmt::skip]
pub(super) fn horizontal_bars(ui: &mut Ui<'_>, state: &mut DiffState, height: f32) {
    let gutter = crate::diff::gutter_width(state) + crate::diff::indicator_width(state) + 7.;
    let moved = row().width_full().height(height).shrink(0.).show(ui, |ui| {
        if state.hunk_actions {
            box_().width(2.).shrink(0.).show(ui);
        }
        let mut moved = None;
        if state.layout == crate::DiffLayout::Split {
            moved = horizontal_bar(
                ui,
                "Old horizontal scroll",
                &mut state.horizontal[0],
                gutter,
                height,
            ).map(|offset| (0, offset));
            box_().width(1.).shrink(0.).background(Color::Border).show(ui);
        }
        horizontal_bar(
            ui,
            "New horizontal scroll",
            &mut state.horizontal[1],
            gutter,
            height,
        ).map(|offset| (1, offset)).or(moved)
    }).inner;
    if let Some((pane, offset)) = moved {
        state.horizontal_pan(pane, offset - state.horizontal[pane].offset);
        ui.request_rebuild();
    }
}

#[rustfmt::skip]
fn horizontal_bar(
    ui: &mut Ui<'_>,
    label: &str,
    pane: &mut Sideways,
    gutter: f32,
    height: f32,
) -> Option<f32> {
    // The scrollbar viewport can snap to an adjacent logical pixel during flex layout.
    const SCROLL_ROUNDING: f32 = 1.01;
    column().width(0.).grow(1.).height(height).padding_left(gutter).padding_right(7.).background(Color::Surface)
        .show(ui, |ui| {
            let limit = pane.limit();
            if limit <= 0. {
                return None;
            }
            scroll().axis(ScrollAxis::Horizontal).width_full().height(height).track_offset().aria_label(label)
                .show_with_viewport(ui, |ui, offset, max, _| {
                let offset = if max > 0. { offset / max * limit } else { 0. };
                let changed = (offset - pane.bar_observed).abs() > SCROLL_ROUNDING;
                pane.bar_observed = offset;
                let mut moved = None;
                if (pane.offset - pane.bar_offset).abs() > SCROLL_ROUNDING {
                    ui.scroll_content_to(pane.offset / limit * max);
                    pane.bar_offset = pane.offset;
                } else if changed && (offset - pane.bar_offset).abs() > SCROLL_ROUNDING {
                    pane.bar_offset = offset;
                    moved = Some(offset);
                }
                box_().width(pane.content + crate::projection::SIDEWAYS_END_PADDING).height(height).show(ui);
                moved
            })
        }).inner
}
