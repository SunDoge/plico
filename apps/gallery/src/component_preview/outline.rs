//! Browse a virtualized hierarchy with expandable rows.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let mut state = OutlineState::default();
            state.selection = Some(Default::default());
            state.set_expanded(1u8, true);
            state
        },
        |state, ui| {
            column().width(250.).show(ui, |ui| {
                outline().height(168.).aria_label("Files").generation(1).rows(
                    ui,
                    state,
                    &[1, 4],
                    children,
                    |&id| u64::from(id).into(),
                    label,
                    |ui, id| {
                        text(label(id)).show(ui);
                    },
                );
            });
        },
    );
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
