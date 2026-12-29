//! Interactive vignettes and a clock-driven presentation of the same views.
mod board;
mod checkout;
mod commute;
mod controls;
mod credentials;
mod cursor;
mod desk;
mod documents;
mod files;
mod folders;
mod help;
mod media;
mod onboarding;
mod plan;
mod snippet;
mod verification;
mod weather;
mod weather_timing;
mod writing;

use crate::page::caption;

use plico_tree::{prelude::*, widgets::interaction::InteractionCue};

const TITLES: &[&str] = &[
    "Onboarding",
    "Verification",
    "Code sample",
    "File selection",
    "Commute",
    "Checkout",
    "Media picker",
    "Weather",
    "Help center",
    "Plan pause",
    "Tab groups",
    "Recently deleted",
    "Breadcrumbs",
    "Chat",
    "API keys",
    "Document desk",
    "Writing suggestions",
];

// Time in milliseconds, in the order the scenes appear in the reference.
const SEQUENCE: &[(u64, usize)] = &[
    (0, 0),
    (2_433, 1),
    (4_933, 2),
    (6_583, 3),
    (7_783, 4),
    (9_683, 5),
    (12_200, 6),
    (13_750, 7),
    (16_050, 1),
    (18_250, 8),
    (20_350, 9),
    (22_433, 10),
    (24_300, 11),
    (26_133, 12),
    (28_283, 13),
    (30_583, 14),
    (32_533, 15),
    (33_433, 16),
    (35_333, 0),
];
const RUN_TIME: Duration = Duration::from_secs(38);

#[derive(Default)]
struct StudioScenes {
    board: board::Board,
    desk: desk::Desk,
    controls: controls::Controls,
    checkout: checkout::Checkout,
    documents: documents::Documents,
    files: files::Files,
    writing: writing::Writing,
    weather: weather::Weather,
    verification: verification::Verification,
    folders: folders::Folders,
    credentials: credentials::Credentials,
    media: media::MediaPicker,
    snippet: snippet::Snippet,
    commute: commute::Commute,
}

#[derive(Default)]
pub struct Studio {
    scene: usize,
    pub(super) presentation: bool,
    pub(super) start_on_mount: bool,
    play_started: Option<Duration>,
    entered: Option<Duration>,
    chapter: Option<usize>,
    pub(super) copy: Option<String>,
    scenes: StudioScenes,
    playback_scenes: Option<Box<StudioScenes>>,
}

impl Studio {
    #[component]
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        let now = ui.now();
        if std::mem::take(&mut self.start_on_mount) {
            self.start_playback(Duration::ZERO);
        }
        let reduced = ui.reduced_motion();
        let mut phase = None;
        if let Some(started) = self.play_started {
            let elapsed = now.saturating_sub(started);
            if elapsed >= RUN_TIME {
                self.play_started = None;
                if let Some(scenes) = &mut self.playback_scenes {
                    scenes.controls.finish_onboarding();
                }
            } else {
                let index =
                    SEQUENCE.partition_point(|(at, _)| Duration::from_millis(*at) <= elapsed) - 1;
                let (at, scene) = SEQUENCE[index];
                if self.chapter != Some(index) {
                    self.chapter = Some(index);
                    self.scene = scene;
                    self.entered = Some(started + Duration::from_millis(at));
                }
                let local = (elapsed - Duration::from_millis(at)).as_secs_f32();
                phase = Some(if at == 35_333 {
                    local + 10.
                } else if at == 16_050 { local + 4. } else { local });
                let next = SEQUENCE.get(index + 1).map_or(RUN_TIME, |(ms, _)| Duration::from_millis(*ms));
                ui.request_rebuild_at(started + next);
                if reduced {
                    ui.request_rebuild_at(now + Duration::from_millis(250));
                } else {
                    ui.request_animation_frame();
                }
            }
        }
        if self.presentation {
            self.show_stage(ui, phase, true);
            return;
        }
        column().size_full().gap(12.).show(ui, |ui| {
            control_row(8.).width_full().wrap(true).show(ui, |ui| {
                text(TITLES[self.scene]).font_size(18.).weight(650).grow(1.).show(ui);
                button("Previous").on_click(|| self.select((self.scene + TITLES.len() - 1) % TITLES.len(), now))
                    .show(ui);
                button("Next").on_click(|| self.select((self.scene + 1) % TITLES.len(), now)).show(ui);
                button("Present").on_click(|| {
                    self.presentation = true;
                    self.start_playback(now);
                }).show(ui);
                let playing = self.play_started.is_some();
                button(if playing { "Stop" } else { "Play sequence" }).on_click(|| {
                    if playing {
                        self.stop_playback();
                    } else {
                        self.start_playback(now);
                    }
                }).show(ui);
            });
            self.show_stage(ui, phase, false);
            row().gap(4.).wrap(true).show(ui, |ui| {
                for (index, name) in TITLES.iter().enumerate() {
                    button(*name).key(index).font_size(11.).padding_x(8.).height(29.)
                        .background(if index == self.scene { Color::Selection } else { Color::Panel })
                        .on_click(|| self.select(index, now)).show(ui);
                }
            });
        });
    }

    #[component]
    #[rustfmt::skip]
    fn show_stage(&mut self, ui: &mut Ui<'_>, phase: Option<f32>, presentation: bool) {
        let background = if self.scene == 15 {
            desk::DESK
        } else if ui.theme().surface == Theme::dark().surface {
            Color::Literal(0x222321)
        } else {
            Color::Literal(0xeeefeb)
        };
        let when = self.entered.unwrap_or(ui.now());
        let duration = if self.entered.is_some() && phase.is_none() {
            Duration::from_millis(240)
        } else {
            Duration::ZERO
        };
        let viewport_height = ui.viewport_size()[1];
        let preview_height = (viewport_height - 210.).max(415.);
        let cropped_board = presentation && self.scene == 10;
        let edge_to_edge = presentation && matches!(self.scene, 7 | 10);
        let pinned_top = match (presentation, self.scene) {
            (true, 0) => Some(27.),
            (true, 2) => Some(96.),
            (true, 6) => Some(94.),
            (true, 9) => Some(35.),
            (true, 11) => Some(122.),
            (true, 14) => Some(109.),
            (true, 15) => Some(36.),
            (false, 3 | 11) => Some(((preview_height - files::EXPANDED_HEIGHT) * 0.5).max(24.)),
            _ => None,
        };
        let padding = if edge_to_edge {
            0.
        } else if presentation { 18. } else { 24. };
        let padding_top = pinned_top.unwrap_or(if cropped_board { viewport_height * 0.27 } else { padding });
        scroll().size(FULL, if presentation { viewport_height } else { 0. }).grow(1.)
            .radius(if presentation { 0. } else { 18. }).background(background).show(ui, |ui| {
                column().width_full().position(Position::Relative)
                    .min_height(if presentation { viewport_height } else { preview_height }).padding(padding)
                    .padding_top(padding_top).align(Align::Center)
                    .justify(if cropped_board || pinned_top.is_some() { Justify::Start } else { Justify::Center })
                    .show(ui, |ui| {
                        column().key(self.scene).width_full().max_width(if cropped_board {
                                ui.viewport_width()
                            } else if matches!(self.scene, 10 | 15) { 540. } else { 500. }).show(ui, |ui| {
                                InteractionCue::new(when, duration).show(ui, |ui| {
                                    column().width_full().align(Align::Center).show(ui, |ui| {
                                        self.show_scene_content(ui, phase);
                                    });
                                });
                            });
                        if presentation
                            && self.scene != 7
                            && let Some(elapsed) = phase
                            && !ui.reduced_motion()
                        {
                            cursor::pointer(ui, self.scene, elapsed);
                        }
                    });
            });
    }

    #[component]
    #[rustfmt::skip]
    fn show_scene_content(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let scenes = self.playback_scenes.as_deref_mut().unwrap_or(&mut self.scenes);
        match self.scene {
            0 => scenes.controls.show_onboarding(ui, phase),
            1 => scenes.verification.show(ui, phase),
            2 => scenes.snippet.show(ui, phase, &mut self.copy),
            3 | 11 => scenes.files.show(ui, phase, self.scene == 11),
            4 => scenes.commute.show(ui, phase),
            5 => scenes.checkout.show(ui, phase),
            6 => scenes.media.show(ui, phase),
            7 => scenes.weather.show(ui, phase, self.presentation),
            8 => scenes.controls.show_help(ui, phase),
            9 => scenes.controls.show_plan(ui, phase),
            10 => scenes.board.show(ui, phase, self.presentation),
            12 => scenes.folders.show(ui, phase),
            13 => scenes.documents.show_chat(ui, phase),
            14 => scenes.credentials.show(ui, phase, &mut self.copy),
            15 => scenes.desk.show(ui, phase),
            _ => scenes.writing.show(ui, phase),
        };
    }

    fn start_playback(&mut self, now: Duration) {
        self.play_started = Some(now);
        self.playback_scenes = Some(Box::default());
        self.chapter = None;
    }

    fn stop_playback(&mut self) {
        self.play_started = None;
        self.playback_scenes = None;
    }

    pub(super) fn leave_presentation(&mut self) {
        self.presentation = false;
        self.stop_playback();
    }

    fn select(&mut self, scene: usize, now: Duration) {
        self.stop_playback();
        self.scene = scene;
        self.entered = Some(now);
    }
}

fn heading(title: &str) -> plico_tree::widgets::Text<'_> {
    text(title).font_size(19.).weight(650)
}

fn action(label: &str) -> plico_tree::widgets::Button<'_> {
    button(label).ghost().height(34.).radius(8.).font_size(13.)
}

fn primary(label: &str) -> plico_tree::widgets::Button<'_> {
    action(label)
        .background(Color::Literal(0x1c1d1b))
        .text_color(Color::Literal(0xffffff))
}

fn phase_time(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds.max(0.))
}

fn seek_timeline(duration: Duration, time: Duration) -> TimelineOptions {
    TimelineOptions {
        duration: Some(duration),
        seek: Some(time),
        ..Default::default()
    }
}

/// Ease a scripted beat without tying its progress to the render rate.
fn beat(elapsed: f32, start: f32, duration: f32) -> f32 {
    let t = ((elapsed - start) / duration).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod trajectory_tests;
