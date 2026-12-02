//! Browse a virtualized hierarchy with expandable rows.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| {
        let mut state = OutlineState::default();
        state.selection = Some(Default::default());
        state.set_expanded(1, true);
        state
    });
    let mut state = source.get();
    column(cx).width(250.) + |cx| {
        outline(cx).height(168.).aria_label("Files").generation(1).rows(
            &mut state,
            &[1, 4],
            children,
            |&id| u64::from(id).into(),
            label,
            |cx, id| {
                text(cx, label(id));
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
