use super::{PAPER, VIOLET};
use plico::{ImageAsset, prelude::*};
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
        let steps = ((now - self.start).as_nanos() * FPS / 1_000_000_000)
            .min(u128::from(self.first.abs_diff(self.last))) as u32;
        if self.first <= self.last {
            self.first + steps
        } else {
            self.first - steps
        }
    }
}

#[component]
#[rustfmt::skip]
pub(crate) fn splash_switch(cx: &mut UiContext, label: &str, checked: &mut bool) {
    let playback = cx.state(|| None::<Playback>);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    let before = *checked;
    let current = playback.get().filter(|_| !calm);
    column(cx).width(198.).height(218.).position(Position::Relative).background(PAPER).radius(14.) + |cx| {
        switch_base(cx, label, checked).width(108.).height(54.).absolute(45., 92.).radius(27.)
            .children(|cx, response| {
            let rest = if response.checked() { LAST } else { 0 };
            let mut clip = current;
            if calm || (!response.changed() && clip.is_some_and(|play| play.last != rest)) {
                clip = None;
            } else if response.changed() {
                let displayed =
                    current.map_or(if before { LAST } else { 0 }, |play| play.frame(now));
                clip = Some(Playback {
                    start: now,
                    first: if response.checked() { displayed } else { displayed.min(REVERSE_LAST) },
                    last: rest,
                });
            }
            let frame = clip.map_or(rest, |play| play.frame(now));
            if let Some(play) = clip.filter(|play| frame != play.last) {
                let steps = u128::from(frame.abs_diff(play.first)) + 1;
                let nanos = (steps * 1_000_000_000).div_ceil(FPS);
                cx.request_rebuild_at(play.start + Duration::from_nanos(nanos as u64));
            } else {
                clip = None;
            }
            playback.set(clip);

            column(cx).width(CELL_W).height(CELL_H).absolute(-21., -88.6).clip(true) + |cx| {
                let width = CELL_W * COLUMNS as f32;
                let height = CELL_H * 6.;
                column(cx).width(width).height(height).absolute(-CELL_W * (frame % COLUMNS) as f32,
                    -CELL_H * (frame / COLUMNS) as f32) + |cx|
                {
                    image(cx, &SHEET).size(width, height);
                };
            };
            if response.focused() {
                column(cx).width(116.).height(62.).absolute(-4., -4.).radius(31.).border(2., VIOLET).end();
            }
        });
    };
}
