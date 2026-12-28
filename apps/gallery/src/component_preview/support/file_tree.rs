use plico_tree::prelude::OutlineState;

pub(in crate::component_preview) const ROOTS: &[u8] = &[1, 4];

pub(in crate::component_preview) fn children(id: &u8) -> Option<&'static [u8]> {
    (*id == 1).then_some(&[2, 3])
}

pub(in crate::component_preview) fn label(id: &u8) -> &'static str {
    match id {
        1 => "src",
        2 => "lib.rs",
        3 => "widgets.rs",
        _ => "README.md",
    }
}

pub(in crate::component_preview) fn state() -> OutlineState<u8> {
    let mut state = OutlineState::default();
    state.selection = Some(Default::default());
    state.set_expanded(1, true);
    state
}
