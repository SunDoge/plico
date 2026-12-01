//! Show multiple columns in a virtualized hierarchy.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| {
        let mut state = OutlineTableState::default();
        state.table.selection = Some(Default::default());
        state.set_expanded(1, true);
        state
    });
    let mut state = source.get();
    let mut columns = [
        TableColumnSpec::new("name", "File"),
        TableColumnSpec::new("type", "Type"),
    ];
    columns[0].width = 160.;
    columns[1].width = 72.;
    column(cx).width_percent(100.).max_width(px(270.)) + |cx| {
        outline_table(cx).height(168.).aria_label("Project files").generation(1).rows(
            &mut state,
            &columns,
            &[1, 4],
            children,
            |&id| u64::from(id).into(),
            label,
            |cx, id, column| {
                text(
                    cx,
                    if column == 0 {
                        label(id)
                    } else if *id == 1 { "Folder" } else { "File" },
                );
            },
        );
    };
    source.set(state);
}

fn children(id: &u8) -> Option<&'static [u8]> {
    (*id == 1).then_some(&[2, 3])
}

fn label(id: &u8) -> &'static str {
    match id {
        1 => "src",
        2 => "lib.rs",
        3 => "widgets.rs",
        _ => "README.md",
    }
}
