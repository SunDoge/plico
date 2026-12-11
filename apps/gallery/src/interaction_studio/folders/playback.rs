//! Fixed-clock breadcrumb playback. Moving labels live above both placements.

use plico_tree::prelude::*;

use super::{PARENTS, Route, beat, caption};

const SELECTS_AT: f32 = 0.032;
const MENU_AT: f32 = 0.965;
const CLIENTS_AT: f32 = 1.642;

#[derive(Clone, Copy)]
pub(super) struct PathFrame {
    time: f32,
    reduced: bool,
}

impl PathFrame {
    pub(super) fn sample(time: f32, reduced: bool) -> Self {
        Self { time, reduced }
    }

    pub(super) fn route(self) -> Route {
        if self.time < SELECTS_AT {
            Route::Holiday
        } else if self.time < CLIENTS_AT {
            Route::Selects
        } else {
            Route::Parent(0)
        }
    }

    pub(super) fn row_opacity(self, page: Route, index: usize) -> f32 {
        if self.reduced {
            return f32::from(page == self.route());
        }
        let stagger = index as f32 * 0.024;
        match page {
            Route::Holiday => 1. - beat(self.time, SELECTS_AT + stagger, 0.095),
            Route::Selects => {
                beat(self.time, 0.064 + stagger, 0.16)
                    * (1. - beat(self.time, CLIENTS_AT - 0.036 + 0.5 * stagger, 0.108))
            }
            Route::Parent(0) => beat(self.time, CLIENTS_AT + 0.065 + stagger, 0.125),
            _ => 0.,
        }
    }

    pub(super) fn footer_opacity(self) -> f32 {
        if self.reduced {
            1.
        } else {
            self.row_opacity(self.route(), 2)
        }
    }

    fn motion(self, start: f32, duration: f32) -> f32 {
        if self.reduced {
            f32::from(self.time >= start)
        } else {
            Easing::cubic_bezier(0.22, 0.57, 0.31, 1.)
                .sample(f64::from((self.time - start) / duration)) as f32
        }
    }
}

fn x(value: f32) -> Length {
    Length::Percent(value * (100. / 452.))
}

#[component]
#[rustfmt::skip]
pub(super) fn overlay(ui: &mut Ui<'_>, frame: PathFrame) {
    let selects = frame.motion(SELECTS_AT + if frame.reduced { 0. } else { 0.012 }, 0.245);
    let squeeze = frame.motion(SELECTS_AT, 0.28);
    let clients = frame.motion(CLIENTS_AT, 0.26);
    let first_row = frame.motion(CLIENTS_AT + 0.028, 0.24);
    let menu = frame.motion(MENU_AT, 0.165);
    let close = if frame.reduced { frame.motion(CLIENTS_AT, 0.20) } else { beat(frame.time, CLIENTS_AT + 0.06, 0.15) };
    let menu_opacity = menu * (1. - close);
    let old_path = 1. - frame.motion(CLIENTS_AT, 0.115);
    let keep_path = 1. - squeeze;

    row().absolute(0., 6.).height(28.).gap(7.).align(Align::Center).show(ui, |ui| {
        column().size(20., 20.).radius(6.).background(Color::Foreground).align(Align::Center)
            .justify(Justify::Center).show(ui, |ui| {
                text("F").font_size(11.).weight(700).color(Color::Panel).show(ui);
            });
        caption("Fieldwork").font_size(15.).show(ui);
        caption("›").opacity(old_path.max(frame.motion(CLIENTS_AT + 0.24, 0.12))).show(ui);
    });
    label(ui, "···", [138., 11.], [138., 11.], 0., old_path, true);
    label(ui, "›  Campaigns", [174., 11.], [174., 11.], 0., keep_path * old_path, true);
    label(ui, "›  Holiday 2026", [300., 11.], [186., 11.], squeeze, old_path, true);

    if menu_opacity > 0.005 {
        column().absolute(x(123.), 35. - 5. * (1. - menu)).width(188.).height(130.).radius(10.).background(Color::Panel)
            .border(1., Color::Border).opacity(menu_opacity).show(ui, |_| {});
        // The menu keeps its backing while the two labels depart for their new placements.
        label(ui, "Campaigns", [199., 132.], [199., 132.], 0., menu_opacity * (1. - frame.motion(CLIENTS_AT, 0.09)),
            true);
        for (index, left) in [133., 149., 165.].into_iter().enumerate() {
            let glyph = frame.motion(MENU_AT + index as f32 * 0.032, 0.13) * old_path;
            column().key(index).absolute(x(left), 48. + 39. * index as f32).opacity(glyph).show(ui, |ui| {
                icon(&crate::icons::FOLDER).size(16., 16.).color(Color::Muted).show(ui);
            });
        }
    }
    label(ui, "Final selects", [55., 73.], [333., 11.], selects, old_path, false);
    label(ui, PARENTS[0], [171., 52.], [143., 11.], clients, menu.max(clients), false);
    label(ui, PARENTS[1], [188., 87.], [68., 77.], first_row, frame.motion(MENU_AT + 0.031, 0.165).max(first_row),
        false);
}

#[component]
fn label(
    ui: &mut Ui<'_>,
    value: &str,
    from: [f32; 2],
    to: [f32; 2],
    t: f32,
    ink: f32,
    muted: bool,
) {
    if ink <= 0.005 {
        return;
    }
    let [left, top] = [
        from[0] + (to[0] - from[0]) * t,
        from[1] + (to[1] - from[1]) * t,
    ];
    column().absolute(x(left), top).show(ui, |ui| {
        text(value)
            .font_size(16.)
            .weight(if muted { 480 } else { 630 })
            .color(if muted {
                Color::Muted
            } else {
                Color::Foreground
            })
            .opacity(ink)
            .show(ui);
    });
}
