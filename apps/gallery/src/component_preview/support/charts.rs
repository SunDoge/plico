use plico_tree::{
    Ui,
    widgets::{Flex, column},
};

pub(in crate::component_preview) fn chart_column() -> Flex {
    column().width_full().gap(8.)
}

pub(in crate::component_preview) fn with_chart_state<State: 'static>(
    ui: &mut Ui<'_>,
    initial: fn() -> State,
    show_chart: fn(&mut Ui<'_>, &mut State),
) {
    ui.local(initial, |state, ui| {
        chart_column().show(ui, |ui| show_chart(ui, state));
    });
}
