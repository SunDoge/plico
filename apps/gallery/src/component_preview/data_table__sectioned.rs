//! Browse a grouped build history with expanded rows for failures.
//! @name Grouped rows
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
    let columns = [TableColumnSpec::new("build", "Build history")];
    column(cx).width(320.) + |cx| {
        table(cx).height(204.).aria_label("Build history").section_headers(|i| i.is_multiple_of(6)).rows(
            &mut state,
            &columns,
            26,
            |i| (i as u64).into(),
            |i| {
                if i.is_multiple_of(6) { format!("Batch {}", i / 6 + 1) } else { format!("Run {i}") }
            },
            |cx, i, _| {
                if i.is_multiple_of(6) {
                    text!(cx, "Batch {}", i / 6 + 1);
                } else {
                    column(cx).min_height(if i % 3 == 1 { 60. } else { 22. }) + |cx| {
                        text!(cx, "Run {i}");
                        if i % 3 == 1 {
                            text(cx, "Integration checks failed");
                        }
                    };
                }
            },
        );
    };
    source.set(state);
}
