//! MyGO gallery's pill switch built on SwitchBase (2b2ff53d, MIT).
//! @name Starred
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |on, ui| {
            let border = if *on { Color::Accent } else { Color::Border };
            let ink = if *on { Color::OnAccent } else { Color::Foreground };
            let face = if *on { Color::Accent } else { Color::Rgba(0) };
            let pill = switch_base("Starred", *on).gap(6.).padding_y(5.).padding_x(12.).radius(999.).border(1., border)
                .background(face).align(Align::Center).show_children(ui, |ui| {
                    icon(&crate::icons::STAR).size(16., 16.).color(ink).show(ui);
                    text("Starred").color(ink).semantic_hidden().show(ui);
                });
            if pill.clicked() {
                *on = !*on;
                ui.request_rebuild();
            }
        },
    );
}
