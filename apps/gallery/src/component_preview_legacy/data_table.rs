//! Scroll and select cells in a table with virtualized rows.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| {
        let mut state = TableState::default();
        state.selection = Some(Default::default());
        state
    });
    let mut state = source.get();
    let mut columns = [
        TableColumnSpec::new("project", "Project"),
        TableColumnSpec::new("status", "Status"),
    ];
    columns[0].width = 130.;
    columns[1].width = 90.;
    column(cx).width_percent(100.).max_width(px(360.)) + |cx| {
        table(cx).height(180.).cell_select(true).aria_label("Recent builds").rows(
            &mut state,
            &columns,
            120,
            |index| (index as u64).into(),
            |index| format!("Build {}", index + 1),
            |cx, index, column| {
                if column == 0 {
                    text!(cx, "Build {}", index + 1);
                } else {
                    text(cx, if index.is_multiple_of(5) { "Queued" } else { "Ready" });
                }
            },
        );
    };
    source.set(state);
}
