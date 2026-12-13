//! The retained Motion Wall shares the original clock, breakpoints and samples.

use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use plico::drawing::Rect;
use plico_tree::{
    prelude::*,
    widgets::{Button, Text, progress_ring_sized},
};

use crate::{LOGO, icons};

use super::{Frame, GAP, Look, MotionWall, PERIOD, PHOTOS, smooth, swell};

mod capacity;
mod credentials;
mod editing;
mod sharing;
mod status;
mod tools;
use capacity::*;
use credentials::*;
use editing::*;
use sharing::*;
use status::*;
use tools::*;

static MONO: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("monospace"));

type Specimen = fn(&mut Ui<'_>, Frame, f32, &mut MotionState);
const BAND_HEIGHTS: [f32; 4] = [281., 111., 278., 111.];
const BANDS: [[(&str, Specimen); 5]; 4] = [
    [
        ("Storage", storage),
        ("Studio plan", plan),
        ("Activity", activity),
        ("Review", review),
        ("Share project", share),
    ],
    [
        ("Command", command),
        ("Export", export),
        ("Reactions", reaction),
        ("Seats", seats),
        ("Access code", access),
    ],
    [
        ("Post", post),
        ("Checklist", checklist),
        ("Search", search),
        ("Password strength", password),
        ("Field notes", scenes),
    ],
    [
        ("View", view),
        ("Preview", preview),
        ("Release", release),
        ("Output level", level),
        ("Status", status_island),
    ],
];

struct MotionState {
    start: Option<Duration>,
    storage: (bool, Option<Duration>),
    plan: (usize, Option<Duration>),
    activity: bool,
    review: (String, String),
    share: (Vec<String>, String),
    command: bool,
    export: Option<Duration>,
    reaction: bool,
    seats: i32,
    access: String,
    post: (String, Option<Duration>),
    checklist: [bool; 4],
    search: (String, Option<usize>),
    password: (plico::TextBuffer, bool),
    scenes: usize,
    view: usize,
    preview: bool,
    release: (Option<Duration>, bool),
    level: f64,
    status_island: (usize, Option<Duration>),
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            start: None,
            storage: (false, None::<Duration>),
            plan: (0usize, None::<Duration>),
            activity: false,
            review: (String::new(), String::new()),
            share: (
                vec![String::from("Mira"), String::from("Ren")],
                String::new(),
            ),
            command: false,
            export: None::<Duration>,
            reaction: false,
            seats: 3i32,
            access: String::new(),
            post: (String::new(), None::<Duration>),
            checklist: [true, false, false, false],
            search: (String::new(), None::<usize>),
            password: (plico::TextBuffer::secret(), false),
            scenes: 0usize,
            view: 0usize,
            preview: false,
            release: (None::<Duration>, false),
            level: 42.,
            status_island: (0usize, None::<Duration>),
        }
    }
}

impl MotionWall {
    pub fn show_retained(&mut self, ui: &mut Ui<'_>, width: f32) {
        ui.local(MotionState::default, |state, ui| {
            self.show_wall(ui, width, state)
        });
    }

    fn show_wall(&mut self, ui: &mut Ui<'_>, width: f32, state: &mut MotionState) {
        let width = width.max(1.);
        let look = Look::new(ui.theme().is_dark());
        let playing = self.autoplay && !ui.display_preferences().reduce_motion;
        let time = if playing {
            let now = ui.now();
            let start = *state.start.get_or_insert(now);
            ui.request_animation_frame();
            Some(now.saturating_sub(start).as_secs_f32().rem_euclid(PERIOD))
        } else {
            state.start = None;
            None
        };
        let padding = if width >= 850. { 20. } else { 12. };
        let columns = if width >= 1190. {
            5
        } else if width >= 884. {
            3
        } else if width >= 515. {
            2
        } else {
            1
        };
        let tile_width =
            ((width - 2. * padding - (columns - 1) as f32 * GAP - 1.) / columns as f32).max(1.);
        let frame = Frame { time, look };
        scroll()
            .size_full()
            .background(look.canvas)
            .padding(padding)
            .gap(GAP)
            .show(ui, |ui| {
                row()
                    .width_full()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .wrap(true)
                    .gap(8.)
                    .show(ui, |ui| {
                        row().align(Align::Center).gap(8.).show(ui, |ui| {
                            svg(&LOGO).size(20., 20.).show(ui);
                            text("Motion Wall")
                                .font_size(22.)
                                .weight(700)
                                .color(look.ink)
                                .show(ui);
                        });
                        if self.presentation {
                            text("Plico Gallery")
                                .font_size(13.)
                                .weight(600)
                                .color(look.muted)
                                .show(ui);
                        } else {
                            checkbox("Play animations", &mut self.autoplay).show(ui);
                        }
                    });
                for (band, specimens) in BANDS.iter().enumerate() {
                    for (index, lane) in specimens.chunks(columns).enumerate() {
                        row()
                            .key((band, index))
                            .width_full()
                            .gap(GAP)
                            .shrink(0.)
                            .show(ui, |ui| {
                                for &(title, show) in lane {
                                    specimen(
                                        ui,
                                        title,
                                        show,
                                        frame,
                                        tile_width,
                                        BAND_HEIGHTS[band],
                                        state,
                                    );
                                }
                            });
                    }
                }
            });
    }
}

fn specimen(
    ui: &mut Ui<'_>,
    title: &'static str,
    show: Specimen,
    frame: Frame,
    width: f32,
    height: f32,
    state: &mut MotionState,
) {
    let compact = height < 120.;
    column()
        .key(title)
        .size(width, height)
        .shrink(0.)
        .padding(16.)
        .gap(12.)
        .justify(Justify::Center)
        .align(if compact {
            Align::Center
        } else {
            Align::Stretch
        })
        .radius(15.)
        .background(frame.look.card)
        .clip(true)
        .show(ui, |ui| {
            if !compact {
                text(title)
                    .font_size(13.)
                    .weight(650)
                    .color(frame.look.muted)
                    .show(ui);
            }
            show(ui, frame, (width - 32.).max(1.), state);
        });
}

fn update_state<T: PartialEq>(ui: &mut Ui<'_>, target: &mut T, value: T) {
    if *target != value {
        *target = value;
        ui.request_rebuild();
    }
}

fn capsule_button(label: &str, height: f32) -> Button<'_> {
    button_base(label)
        .height(height)
        .radius(height * 0.5)
        .align(Align::Center)
}

fn caption<'a>(label: &'a str, look: Look) -> Text<'a> {
    text(label).font_size(13.).color(look.muted)
}

fn continue_progress(ui: &mut Ui<'_>, started: Option<Duration>, duration: Duration) {
    if !ui.display_preferences().reduce_motion {
        ui.request_animation_frame();
    } else if let Some(start) = started {
        ui.request_rebuild_at(start + duration);
    }
}
