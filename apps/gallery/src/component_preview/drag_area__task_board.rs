//! Move tasks between columns or press Escape to cancel a drag.
// MyGO examples/gallery/main.go, controls (2b2ff53d, MIT).
//! @name Task board
//! @tall

use plico_tree::prelude::*;

const TASKS: [&str; 4] = [
    "Write the docs",
    "Fix the layout",
    "Ship it",
    "Plan the release",
];

#[derive(Clone, Copy)]
struct TaskId(usize);

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || ([false, false, false, true], [None::<plico_tree::NodeId>; 2]),
        |(completed, col_ids), ui| {
            drag_drop_scope::<TaskId, _>(ui, |ui| {
                row().width_full().max_width(px(520.)).gap(12.).align(Align::Start).show(ui, |ui| {
                    for (ci, (done, title)) in
                        [(false, "To do"), (true, "Done")].into_iter().enumerate()
                    {
                        let target = col_ids[ci].map(|id| drop_target_for::<TaskId>(ui, id))
                            .unwrap_or(DropTargetResponse {
                            over: None,
                            dropped: None,
                        });
                        if let Some(id) = target.dropped {
                            completed[id.0] = done;
                            ui.request_rebuild();
                        }
                        let highlight = target.over.is_some_and(|id| completed[id.0] != done);
                        let (stroke, ink) = if highlight { (2., Color::Accent) } else { (1., Color::Border) };
                        let id = column().key(title).group(title).width(0.).grow(1.).min_width(0.).min_height(150.)
                            .gap(6.).padding(10.).radius(8.).background(Color::Panel).border(stroke, ink)
                            .show_id(ui, |ui| {
                            text(title).weight(600).show(ui);
                            for (index, name) in TASKS.into_iter().enumerate()
                                .filter(|(i, _)| completed[*i] == done)
                            {
                                drag_source(TaskId(index)).key(name).padding_y(7.).padding_x(10.).radius(6.)
                                    .background(Color::Surface).border(1., Color::Border)
                                    .cursor(CursorStyle::Pointer).show(ui, |ui| {
                                        text(name).show(ui);
                                    });
                            }
                        }).0;
                        col_ids[ci] = Some(id);
                    }
                });
            });
        },
    );
}
