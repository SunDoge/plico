use super::{
    INK, PAPER, PINK, VIOLET,
    effects::{ease_out, line, puff, shards},
};
use plico::drawing::{Drawing, Point};
use plico_tree::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct Toast {
    born: Duration,
    closing: Option<Duration>,
}

/// One replaceable notice. Keep it in application state and mount with `show`.
#[derive(Default)]
pub struct StreakToast {
    message: String,
    active: Option<Toast>,
}

impl StreakToast {
    /// Replace the current notice and restart its timeout.
    pub fn notify(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.active = None;
    }

    pub fn is_open(&self) -> bool {
        !self.message.is_empty()
    }

    /// Reserve space only while a notice is visible. Position via the parent.
    #[component]
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>, dismiss_label: &str) {
        if !self.is_open() {
            return;
        }
        let now = ui.now();
        let calm = ui.reduced_motion();
        let toast = self.active.get_or_insert_with(|| {
            ui.announce(&self.message);
            Toast {
                born: now,
                closing: None,
            }
        });
        let deadline = toast.born + Duration::from_millis(2600);
        if now >= deadline && toast.closing.is_none() {
            toast.closing = Some(deadline);
        }
        if let Some(closing) = toast.closing {
            if calm || now.saturating_sub(closing) >= Duration::from_millis(290) {
                self.message.clear();
                self.active = None;
                return;
            }
            ui.request_animation_frame();
        } else {
            ui.request_rebuild_at(deadline);
        }
        crate::artwork(ui, [23., 83., 218., 53.], |ui| {
            let age = now.saturating_sub(toast.born).as_secs_f64();
            let t = (!calm && age < 0.98).then_some(age);
            let x = t.map_or(0., |t| -235. * (t * 24.).cos() * (-t * 16.).exp());
            let shrink = toast.closing.map_or(1., |closing| {
                (1. - ease_out(now.saturating_sub(closing).as_secs_f64() / 0.29)).max(0.01) as f32
            });
            if let Some(t) = t {
                ui.request_animation_frame();
                canvas((t, x), paint_entry).absolute(0., 0.).size(264., 218.).show(ui);
                #[cfg(feature = "lettering")]
                let land = t - 0.12;
                #[cfg(feature = "lettering")]
                if (0. ..0.84).contains(&land) {
                    let settle = 0.55
                        + 0.45 * ease_out(land * 9.)
                        + 0.16 * (-land * 6.).exp() * (land * 28.).sin();
                    let width = 114. * settle as f32;
                    let height = width * 0.58;
                    let alpha = (1. - ((land / 0.84 - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32;
                    column().absolute(87. - width / 2., 57. - height / 2.).size(width, height).opacity(alpha)
                        .child(image(&super::effects::ZUZA).size(width, height)).show(ui);
                }
            }
            control_row(6.).absolute(23., 83.).translate(x as f32, 0.).size(218., 53.).radius(13.).background(PAPER)
                .border(2.8, INK).padding_left(11.).scale(shrink).opacity(shrink).show(ui, |ui| {
                    text("✓").font_size(18.).weight(800).color(PINK).show(ui);
                    text(&self.message).font_size(13.).weight(750).grow(1.).color(INK).show(ui);
                    button_base(dismiss_label).size(43., 44.).center()
                        .child(text("×").font_size(20.).color(VIOLET).semantic_hidden()).show(ui).response
                        .on_click(ui, || toast.closing = Some(now));
                });
        });
    }
}

fn paint_entry(&(t, x): &(f64, f64), _: CanvasFrame, art: &mut Drawing) -> bool {
    let land = t - 0.12;
    if t < 0.31 {
        for i in 0..6 {
            let y = 92. + f64::from(i) * 7.;
            let left = (x + f64::from(i) * 5.).max(0.);
            line(
                art,
                Point::new(left, y),
                Point::new(left + 34., y),
                VIOLET,
                (0.31 - t) * 6.,
            );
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
