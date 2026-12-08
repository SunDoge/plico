use super::{PAPER, VIOLET};
use plico::ImageAsset;
use plico_tree::prelude::*;
use std::time::Duration;

static SHEET: ImageAsset = ImageAsset::new(include_bytes!("../../assets/sakuga/toggle.webp"));
const COLUMNS: u32 = 8;
const CELL_W: f32 = 150.;
const CELL_H: f32 = 162.5;
const LAST: u32 = 42;
const REVERSE_LAST: u32 = 11;
const FPS: u128 = 30;

#[derive(Clone, Copy, PartialEq)]
struct Playback {
    start: Duration,
    first: u32,
    last: u32,
}

impl Playback {
    fn frame(self, now: Duration) -> u32 {
        let steps = (now.saturating_sub(self.start).as_nanos() * FPS / 1_000_000_000)
            .min(u128::from(self.first.abs_diff(self.last))) as u32;
        if self.first <= self.last {
            self.first + steps
        } else {
            self.first - steps
        }
    }
}

#[rustfmt::skip]
pub(crate) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, None::<Playback>),
        |(checked, playback), ui| {
            column().size(198., 218.).background(PAPER).radius(14.).show(ui, |ui| {
                let now = ui.now();
                let calm = ui.display_preferences().reduce_motion;
                let rest = if *checked { LAST } else { 0 };
                let frame = if calm { rest } else { playback.map_or(rest, |clip| clip.frame(now)) };
                if let Some(clip) = playback.filter(|clip| !calm && frame != clip.last) {
                    let steps = u128::from(frame.abs_diff(clip.first)) + 1;
                    let nanos = (steps * 1_000_000_000).div_ceil(FPS);
                    ui.request_rebuild_at(clip.start + Duration::from_nanos(nanos as u64));
                } else {
                    *playback = None;
                }
                if switch_base("Notifications", *checked).size(108., 54.).absolute(45., 92.).radius(27.)
                    .focus_ring_color(VIOLET).show_children(ui, |ui| {
                        column().size(CELL_W, CELL_H).absolute(-21., -88.6).clip(true).show(ui, |ui| {
                            let width = CELL_W * COLUMNS as f32;
                            let height = CELL_H * 6.;
                            column().absolute(0., 0.).size(width, height).translate(
                                -CELL_W * (frame % COLUMNS) as f32,
                                -CELL_H * (frame / COLUMNS) as f32,
                            ).show(ui, |ui| {
                                image(&SHEET).size(width, height).show(ui);
                            });
                        });
                    }).clicked()
                {
                    *checked = !*checked;
                    *playback = (!calm).then_some(Playback {
                        start: now,
                        first: if *checked { frame } else { frame.min(REVERSE_LAST) },
                        last: if *checked { LAST } else { 0 },
                    });
                    ui.request_rebuild();
                }
            });
        },
    );
}
