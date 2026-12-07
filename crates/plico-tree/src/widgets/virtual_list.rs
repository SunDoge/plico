//! Fixed-height virtual rows on a retained scrolling viewport.

use std::hash::Hash;

use crate::{
    ui::Ui,
    widgets::{box_, column, scroll},
};

/// Display a window of fixed-height rows from a larger collection.
///
/// The scroll extent always includes every row. Visible rows and a small
/// overscan band are declared with identities based on their indices.
#[track_caller]
#[rustfmt::skip]
pub fn virtual_list(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    reveal: Option<usize>,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let scroll = scroll().reveal_item(reveal.filter(|&index| index < count), row_height.max(1.));
    virtual_rows(ui, scroll, count, row_height, viewport_height.max(row_height.max(1.)), |index| index, render_row);
}

/// Virtualize fixed-height rows by business identity and animate moves of retained rows.
/// Entering the overscan window mounts a row at rest. Ordinary scrolling only changes which
/// rows are declared and does not start a transition.
#[track_caller]
#[rustfmt::skip]
pub fn virtual_list_keyed<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    animation: plico::Animation,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    let row_height = row_height.max(1.);
    virtual_rows(
        ui,
        scroll(),
        count,
        row_height,
        viewport_height.max(row_height),
        row_key,
        |ui, index| {
            let target = index as f32 * row_height;
            let offset = ui.animate_to(target, animation) - target;
            column().size_full().translate(0., offset).show(ui, |ui| render_row(ui, index));
        },
    );
}

#[track_caller]
#[rustfmt::skip]
pub(super) fn virtual_rows<K: Hash>(
    ui: &mut Ui<'_>,
    scroll: super::Scroll,
    count: usize,
    row_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) -> crate::NodeId {
    const OVERSCAN: usize = 3;
    let row_height = row_height.max(1.);
    let window_rows = (viewport_height / row_height).ceil() as usize;
    scroll.width_full().height(viewport_height).show_virtual(ui, row_height, |ui, first_visible| {
        let first = first_visible.saturating_sub(OVERSCAN).min(count);
        let end = first.saturating_add(window_rows.saturating_add(OVERSCAN * 2)).min(count);
        if first != 0 {
            box_().width_full().height(first as f32 * row_height).show(ui);
        }
        for index in first..end {
            column().key(row_key(index)).width_full().height(row_height).show(ui, |ui| {
                render_row(ui, index);
            });
        }
        if end < count {
            box_().width_full().height((count - end) as f32 * row_height).show(ui);
        }
    })
}

/// Display a window of mixed-height rows measured as they become visible.
#[track_caller]
#[rustfmt::skip]
pub fn variable_virtual_list<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    variable_virtual_list_reveal(ui, count, estimated_height, viewport_height, row_key, None, render_row);
}

/// Display a mixed-height list and optionally reveal a row by index.
#[track_caller]
#[rustfmt::skip]
pub fn variable_virtual_list_reveal<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    estimated_height: f32,
    viewport_height: f32,
    row_key: impl Fn(usize) -> K,
    reveal: Option<usize>,
    mut render_row: impl FnMut(&mut Ui<'_>, usize),
) {
    const OVERSCAN: usize = 3;
    let est = estimated_height.max(1.);
    let viewport = viewport_height.max(est);
    let window_rows = (viewport / est).ceil() as usize;
    scroll().width_full().height(viewport).reveal_item(reveal.filter(|&index| index < count), est)
        .show_virtual(ui, est, |ui, first_visible| {
        let first = first_visible.saturating_sub(OVERSCAN).min(count);
        let end = first.saturating_add(window_rows.saturating_add(OVERSCAN * 2)).min(count);
        if first != 0 {
            box_().width_full().height(first as f32 * est).show(ui);
        }
        for index in first..end {
            column().key(row_key(index)).width_full().show(ui, |ui| {
                render_row(ui, index);
            });
        }
        if end < count {
            box_().width_full().height((count - end) as f32 * est).show(ui);
        }
    });
}
