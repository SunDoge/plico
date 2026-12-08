use super::{
    INK, PAPER, PINK, VIOLET,
    effects::{ZUZA, ease_out, line, puff, shards},
};
use plico::drawing::{Drawing, Point};
use plico_tree::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
struct Toast {
    born: Duration,
    closing: Option<Duration>,
}

#[rustfmt::skip]
pub(crate) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None::<Toast>,
        |notification, ui| {
            let now = ui.now();
            let calm = ui.display_preferences().reduce_motion;
            column().size(264., 218.).background(PAPER).radius(14.).clip(true).show(ui, |ui| {
                if button("Notify").absolute(77., 168.).size(110., 44.).show(ui).clicked() {
                    *notification = Some(Toast {
                        born: now,
                        closing: None,
                    });
                    ui.announce("Saved successfully!");
                    ui.request_rebuild();
                }
                let Some(toast) = notification.as_mut() else {
                    return;
                };
                let deadline = toast.born + Duration::from_millis(2600);
                if now >= deadline && toast.closing.is_none() {
                    toast.closing = Some(deadline);
                }
                if let Some(closing) = toast.closing {
                    if calm || now.saturating_sub(closing) >= Duration::from_millis(290) {
                        *notification = None;
                        return;
                    }
                    ui.request_animation_frame();
                } else {
                    ui.request_rebuild_at(deadline);
                }
                let age = now.saturating_sub(toast.born).as_secs_f64();
                let t = (!calm && age < 0.98).then_some(age);
                let x = t.map_or(0., |t| -235. * (t * 24.).cos() * (-t * 16.).exp());
                let shrink = toast.closing.map_or(1., |closing| {
                    (1. - ease_out(now.saturating_sub(closing).as_secs_f64() / 0.29)).max(0.01)
                        as f32
                });
                if let Some(t) = t {
                    ui.request_animation_frame();
                    canvas((t, x), paint_entry).absolute(0., 0.).size(264., 218.).show(ui);
                    let land = t - 0.12;
                    if (0. ..0.84).contains(&land) {
                        let settle = 0.55
                            + 0.45 * ease_out(land * 9.)
                            + 0.16 * (-land * 6.).exp() * (land * 28.).sin();
                        let width = 114. * settle as f32;
                        let height = width * 0.58;
                        let alpha =
                            (1. - ((land / 0.84 - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32;
                        column().absolute(87. - width / 2., 57. - height / 2.).size(width, height).opacity(alpha)
                            .show(ui, |ui| {
                                image(&ZUZA).size(width, height).show(ui);
                            });
                    }
                }
                row().absolute(23., 83.).translate(x as f32, 0.).size(218., 53.).radius(13.).background(PAPER)
                    .border(2.8, INK).padding_left(11.).gap(6.).align(Align::Center).scale(shrink).opacity(shrink)
                    .show(ui, |ui| {
                        text("✓").font_size(18.).weight(800).color(PINK).show(ui);
                        text("Saved successfully!").font_size(13.).weight(750).grow(1.).color(INK).show(ui);
                        if button_base("Dismiss toast").size(43., 44.).align(Align::Center).justify(Justify::Center)
                            .show_children(ui, |ui| {
                                text("×").font_size(20.).color(VIOLET).semantic_hidden().show(ui);
                            }).clicked()
                        {
                            toast.closing = Some(now);
                            ui.request_rebuild();
                        }
                    });
            });
        },
    );
}

#[rustfmt::skip]
fn paint_entry(&(t, x): &(f64, f64), _: CanvasFrame, art: &mut Drawing) -> bool {
    let land = t - 0.12;
            if t < 0.31 {
                for i in 0..6 {
                    let y = 92. + f64::from(i) * 7.;
                    let left = (x + f64::from(i) * 5.).max(0.);
                    line(art, Point::new(left, y), Point::new(left + 34., y), VIOLET, (0.31 - t) * 6.);
                }
            }

            if (0. ..0.6).contains(&land) {
                for (i, x) in [34., 64., 219.].into_iter().enumerate() {
                    puff(art, Point::new(x, 136.), 12., land / 0.6, i);
                }
                shards(art, Point::new(130., 110.), land);
            }
    false
}
