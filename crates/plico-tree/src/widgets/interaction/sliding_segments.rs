//! Equal-width segments drawn over one retained selection indicator.

use plico::{Direction, SvgAsset};

use crate::{
    Align, Color, Justify, Length, Position, Ui, component,
    widgets::{box_, column, row, segmented, svg, text},
};

/// Present a segment group over a shared sliding indicator. The caller may
/// sample the position from its animation or drive it from a recording clock.
/// Icons, when supplied, follow the order of the labels.
#[inline]
pub fn sliding_segments(
    ui: &mut Ui<'_>,
    selected: &mut usize,
    labels: &[&str],
    position: f32,
    height: f32,
    icons: &[SvgAsset],
) -> bool {
    let icons = (!icons.is_empty()).then_some((icons, draw_icon as DrawIcon));
    segments(ui, selected, labels, position, height, icons)
}

type DrawIcon = fn(&mut Ui<'_>, &SvgAsset, Color);

fn draw_icon(ui: &mut Ui<'_>, asset: &SvgAsset, color: Color) {
    svg(asset).size(14., 14.).color(color).show(ui);
}

#[component]
#[rustfmt::skip]
fn segments(
    ui: &mut Ui<'_>,
    selected: &mut usize,
    labels: &[&str],
    position: f32,
    height: f32,
    icons: Option<(&[SvgAsset], DrawIcon)>,
) -> bool {
    if labels.is_empty() {
        return false;
    }
    let last = (labels.len() - 1) as f32;
    let position = if position.is_finite() { position.clamp(0., last) } else { (*selected as f32).min(last) };
    let display = if ui.env::<Direction>() == Some(&Direction::Rtl) { last - position } else { position };
    let segment = 100. / labels.len() as f32;
    column().width_full().height(height).radius(9.).background(Color::Surface)
        .position(Position::Relative).show(ui, |ui| {
            column().absolute(Length::Percent(segment * display), 2.).width(Length::Percent(segment))
                .height((height - 4.).max(0.)).padding_x(3.).show(ui, |ui| {
                    box_().size_full().radius(7.).background(Color::Panel).show(ui);
                });
            segmented(selected, labels).fill_equally().show_custom(
                ui,
                row().width_full().height_full(),
                |item, _| {
                    item.height(height).padding_x(3.).gap(5.).radius(7.).align(Align::Center).justify(Justify::Center)
                },
                |ui, name, active| {
                    let color = if active { Color::Foreground } else { Color::Muted };
                    if let Some((icons, draw)) = icons
                        && let Some(icon) = labels.iter().position(|&label| label == name)
                            .and_then(|index| icons.get(index))
                    {
                        draw(ui, icon, color);
                    }
                    text(name).font_size(12.).weight(if active { 620 } else { 440 }).color(color).semantic_hidden()
                        .show(ui);
                },
            )
        }).inner
}
