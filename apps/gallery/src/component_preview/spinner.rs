use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let size = f32::from(ui.theme().metrics.font_size) * 1.25;
    spinner(size).show(ui);
}
