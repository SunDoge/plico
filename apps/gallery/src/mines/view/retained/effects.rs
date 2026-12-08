//! Confetti and explosion rings repaint independently from the board layout.

use std::time::Duration;

use plico::drawing::{Drawing, Rect};
use plico_tree::prelude::*;

use super::{Board, Status, TINTS, ease};

pub(super) fn celebrate(
    ui: &mut Ui<'_>,
    status: Status,
    started: Duration,
    exploded: Option<usize>,
    board: Board,
    columns: usize,
) {
    match status {
        Status::Won => canvas(started, confetti),
        _ => {
            let Some(cell) = exploded else {
                return;
            };
            let [x, y] = board.position(cell, columns);
            let at = [x + board.tile * 0.5, y + board.tile * 0.5];
            canvas((started, at, board.pitch), explosion)
                .absolute(0., 0.)
                .size_full()
                .show(ui);
            return;
        }
    }
    .absolute(0., 0.)
    .size_full()
    .show(ui);
}

fn confetti(started: &Duration, frame: CanvasFrame, art: &mut Drawing) -> bool {
    let elapsed = frame.now.saturating_sub(*started).as_secs_f32();
    if frame.reduce_motion || elapsed >= 2.5 {
        return false;
    }
    let (width, height) = (frame.size.width, frame.size.height);
    for index in 0..90_u32 {
        let hash = index.wrapping_mul(2654435761);
        let vx = ((hash & 255) as f32 / 255. - 0.5) * width * 1.3;
        let vy = -100. - ((hash >> 8) & 255) as f32;
        let x = width / 2. + vx * elapsed;
        let y = height * 0.4 + vy * elapsed + 160. * elapsed * elapsed;
        if (0. ..=width).contains(&x) && (0. ..=height).contains(&y) {
            let (x, y) = (f64::from(x), f64::from(y));
            art.fill_rounded_rect_with_opacity(
                Rect::new(x, y, x + 5., y + 8.).to_rounded_rect(1.5),
                Color::Literal(TINTS[1 + index as usize % 8]),
                (2.5 - elapsed).min(1.),
            );
        }
    }
    true
}

fn explosion(
    &(started, [x, y], pitch): &(Duration, [f32; 2], f32),
    frame: CanvasFrame,
    art: &mut Drawing,
) -> bool {
    let age = frame.now.saturating_sub(started).as_secs_f32();
    if frame.reduce_motion || age >= 0.9 {
        return false;
    }
    let k = ease(age / 0.9);
    for growth in [1.5, 2.2] {
        let radius = f64::from(pitch * (0.4 + k * growth));
        let (x, y) = (f64::from(x), f64::from(y));
        art.stroke_rounded_rect_with_opacity(
            Rect::new(x - radius, y - radius, x + radius, y + radius).to_rounded_rect(radius),
            Color::Literal(0xe07f6e),
            (1. - k) * 0.8,
            2.,
        );
    }
    true
}

pub(super) fn result_progress(ui: &mut Ui<'_>, at: f64) -> f32 {
    if ui.display_preferences().reduce_motion {
        return 1.;
    }
    let elapsed = (ui.now().as_secs_f64() - at) as f32;
    if elapsed < 0.24 {
        ui.request_animation_frame();
    }
    ease(elapsed / 0.24)
}
