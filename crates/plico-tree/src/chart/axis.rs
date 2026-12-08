//! Axis label slots. Labels keep their measured size without consuming space
//! along the axis, so their centers match the painted grid lines.

use plico::chart::{Side, Tick};

use crate::{
    BoxConstraints, Color, DirtyFlags, LayoutCx, PaintCx, Point, Scene, Size, Ui, Widget,
    WidgetSpec,
    widgets::{box_, column, row, text},
};

pub(super) fn axis(ui: &mut Ui<'_>, side: Side, ticks: &[Tick], x: i16, y: i16) {
    let vertical = matches!(side, Side::Left | Side::Right);
    let position = |tick: &Tick| if vertical { 1. - tick.at } else { tick.at };
    let mut labels: Vec<_> = ticks
        .iter()
        .filter(|tick| (-1e-4..=1.0001).contains(&position(tick)))
        .collect();
    labels.sort_by(|a, b| position(a).total_cmp(&position(b)));

    let track = if vertical { column() } else { row() };
    track.grid_cell(x, y).show(ui, |ui| {
        let mut previous = 0.;
        for (index, tick) in labels.into_iter().enumerate() {
            let offset = position(tick).clamp(previous, 1.);
            spacer(ui, vertical, offset - previous, (index, false));
            ui.keyed((index, true), |ui| {
                ui.container(TickSlot(side), |ui| {
                    text(tick.label.as_str())
                        .font_size(11.)
                        .color(Color::Muted)
                        .show(ui);
                });
            });
            previous = offset;
        }
        spacer(ui, vertical, 1. - previous, (usize::MAX, false));
    });
}

fn spacer(ui: &mut Ui<'_>, vertical: bool, factor: f32, key: (usize, bool)) {
    let space = box_().key(key).grow(factor);
    if vertical {
        space.height(0.).show(ui);
    } else {
        space.width(0.).show(ui);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TickSlot(Side);

impl Widget for TickSlot {
    fn taffy_style(&self) -> taffy::Style {
        let zero = taffy::Dimension::length(0.);
        let auto = taffy::Dimension::auto();
        let size = match self.0 {
            Side::Left | Side::Right => taffy::Size {
                width: auto,
                height: zero,
            },
            Side::Top | Side::Bottom => taffy::Size {
                width: zero,
                height: auto,
            },
        };
        taffy::Style {
            size,
            flex_shrink: 0.,
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let Some(label) = cx.children().first().copied() else {
            return constraints.min;
        };
        let label_size = cx.layout_child(
            label,
            BoxConstraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
        );
        let intrinsic = match self.0 {
            Side::Left | Side::Right => Size::new(label_size.width, 0.),
            Side::Top | Side::Bottom => Size::new(0., label_size.height),
        };
        let size = constraints.constrain(intrinsic);
        let origin = match self.0 {
            Side::Left => Point::new(size.width - label_size.width, -label_size.height * 0.5),
            Side::Right => Point::new(0., -label_size.height * 0.5),
            Side::Top => Point::new(-label_size.width * 0.5, size.height - label_size.height),
            Side::Bottom => Point::new(-label_size.width * 0.5, 0.),
        };
        cx.place_child(label, origin);
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for TickSlot {
    type Widget = Self;
    type Response = ();

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        if self == *widget {
            return (DirtyFlags::empty(), ());
        }
        *widget = self;
        (DirtyFlags::LAYOUT | DirtyFlags::PAINT, ())
    }
}
