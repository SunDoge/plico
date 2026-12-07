//! Move tasks between columns or press Escape to cancel a drag.
// MyGO examples/gallery/main.go, controls (2b2ff53d, MIT).
//! @name Task board
//! @tall
use plico::prelude::*;

const TASKS: [&str; 4] = [
    "Write the docs",
    "Fix the layout",
    "Ship it",
    "Plan the release",
];

#[derive(Clone, Copy)]
struct TaskId(usize);

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| [false, false, false, true]);
    let completed = state.get();
    row(cx).width_percent(100.).max_width(px(520.)).gap(12.).align(Align::Start) + |cx| {
        for (done, title) in [(false, "To do"), (true, "Done")] {
            column(cx).key(title).aria_label(title).width(0.).grow(1.).min_width(0.) + |cx| {
                let target = cx.drop_target::<TaskId>();
                if let Some(id) = target.dropped {
                    let mut next = completed;
                    next[id.0] = done;
                    state.set(next);
                }
                let highlight = target.over.is_some_and(|id| completed[id.0] != done);
                let (stroke, ink) = if highlight { (2., Color::Accent) } else { (1., Color::Border) };
                column(cx).width_percent(100.).min_height(150.).gap(6.).padding(10.).radius(8.)
                    .background(Color::Panel).border(stroke, ink) + |cx|
                {
                    text(cx, title).weight(600);
                    for (index, name) in TASKS.into_iter().enumerate()
                        .filter(|(i, _)| completed[*i] == done)
                    {
                        row(cx).key(name).padding_y(7.).padding_x(10.).radius(6.).background(Color::Surface)
                            .border(1., Color::Border).cursor(plico::CursorStyle::Pointer) + |cx|
                        {
                            cx.drag(TaskId(index));
                            text(cx, name);
                        };
                    }
                };
            };
        }
    };
}
