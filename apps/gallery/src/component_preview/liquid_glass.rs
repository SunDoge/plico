use plico_tree::{prelude::*, widgets::glass_surface};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(480.).height(174.).clip(true).radius(18.).background(Color::Literal(0x4c5481))
        .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
            box_().absolute(-34., -34.).size(220., 220.).radius(110.).background(Color::Literal(0xd58e72)).show(ui);
            box_().absolute(152., 50.).size(300., 130.).radius(65.).background(Color::Literal(0x6aa6af)).show(ui);
            column().padding(22.).show(ui, |ui| {
                glass_surface(ui, LiquidGlass::regular(), 18., 1.).expect("valid liquid glass WGSL");
                text("Liquid Glass").weight(650).color(Color::Literal(0xffffff)).show(ui);
            });
        });
}
