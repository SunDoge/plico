//! Retained declaration of the shared Sakuga checkbox artwork.

use std::time::Duration;

use plico::drawing::Drawing;
use plico_tree::prelude::*;

use super::{
    Change, DOTTED_ZUZA, INK, PAPER, check_reveal, checkbox_spring, paint_face, paint_impact,
    word_pose,
};

#[derive(Default)]
struct State {
    checked: bool,
    focused: bool,
    change: Option<Change>,
    impacts: Vec<Change>,
}

#[rustfmt::skip]
pub(crate) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        let now = ui.now();
        let calm = ui.display_preferences().reduce_motion;
        state.impacts.retain(|change| !calm && now.saturating_sub(change.at).as_secs_f64() < change.life());
        column().size(264., 218.).position(Position::Relative).radius(14.).background(PAPER).show(ui, |ui| {
            let response = checkbox_base("Remember me", state.checked).absolute(48., 93.).size(168., 46.)
                .focus_ring_color(Color::Rgba(0)).align(Align::Center).gap(12.).show_children(ui, |ui| {
                    canvas((state.checked, state.change, state.focused), draw_face).size(38., 38.).shrink(0.)
                        .show(ui);
                    text("Remember me").font_size(15.).weight(500).color(INK).semantic_hidden().show(ui);
                }).response;
            if response.clicked() {
                state.checked = !state.checked;
                if !calm {
                    let change = Change::next(state.change, state.checked, now);
                    state.change = Some(change);
                    state.impacts.push(change);
                } else {
                    state.change = None;
                }
                ui.request_rebuild();
            }
            if state.focused != response.focused() {
                state.focused = response.focused();
                ui.request_rebuild();
            }
            for &change in &state.impacts {
                column().key(change.sequence).absolute(0., 0.).size(264., 218.).show(ui, |ui| {
                    canvas(change, draw_impact).absolute(0., 0.).size(264., 218.).show(ui);
                    let age = now.saturating_sub(change.at).as_secs_f64();
                    if change.checked && age < 0.95 {
                        let [x, y, width, height, rotation] = word_pose(age);
                        column().absolute(x - width * 0.5, y - height * 0.5).size(width, height).show(ui, |ui| {
                            svg(&DOTTED_ZUZA).size(width, height).rotate(rotation).show(ui);
                        });
                        ui.request_animation_frame();
                    }
                });
            }
        });
    });
}

fn draw_face(
    &(checked, change, focused): &(bool, Option<Change>, bool),
    frame: CanvasFrame,
    art: &mut Drawing,
) -> bool {
    if let Some(change) = change.filter(|change| !frame.reduce_motion && change.checked == checked)
    {
        let elapsed = frame.now.saturating_sub(change.at);
        if elapsed < Duration::from_secs(1) {
            let scale = checkbox_spring(change, elapsed).0;
            let scale = if (scale - 1.).abs() < 0.001 {
                1.
            } else {
                scale
            };
            paint_face(
                art,
                scale,
                check_reveal(change, elapsed.as_secs_f64()),
                focused,
            );
            return true;
        }
    }
    paint_face(art, 1., f64::from(checked), focused);
    false
}

fn draw_impact(&change: &Change, frame: CanvasFrame, art: &mut Drawing) -> bool {
    let age = frame.now.saturating_sub(change.at).as_secs_f64();
    if frame.reduce_motion || age >= change.life() {
        return false;
    }
    paint_impact(art, change, age);
    true
}
