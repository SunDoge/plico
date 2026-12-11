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
mod visual;
mod weather;
mod weather_timing;
mod writing;

use std::time::Duration;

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
    pub fn show(&mut self, ui: &mut Ui<'_>) {
        let now = ui.now();
        if std::mem::take(&mut self.start_on_mount) {
            self.start_playback(Duration::ZERO);
        }
        let reduced = ui.display_preferences().reduce_motion;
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
                } else if at == 16_050 {
                    local + 4.
                } else {
                    local
                });
                let next = SEQUENCE
                    .get(index + 1)
                    .map_or(RUN_TIME, |(ms, _)| Duration::from_millis(*ms));
                ui.request_rebuild_at(started + next);
                if reduced {
                    ui.request_rebuild_at(now + Duration::from_millis(250));
                } else {
                    ui.request_animation_frame();
                }
            }
        }
        if self.presentation {
            component_view(|ui| self.stage(ui, phase, true)).show(ui);
            return;
        }
        column().size_full().gap(12.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .wrap(true)
                .show(ui, |ui| {
                    text(TITLES[self.scene])
                        .font_size(18.)
                        .weight(650)
                        .grow(1.)
                        .show(ui);
                    if button("Previous").show(ui).clicked() {
                        self.select((self.scene + TITLES.len() - 1) % TITLES.len(), now);
                        ui.request_rebuild();
                    }
                    if button("Next").show(ui).clicked() {
                        self.select((self.scene + 1) % TITLES.len(), now);
                        ui.request_rebuild();
                    }
                    if button("Present").show(ui).clicked() {
                        self.presentation = true;
                        self.start_playback(now);
                        ui.request_rebuild();
                    }
                    let playing = self.play_started.is_some();
                    if button(if playing { "Stop" } else { "Play sequence" })
                        .show(ui)
                        .clicked()
                    {
                        if playing {
                            self.stop_playback();
                        } else {
                            self.start_playback(now);
                        }
                        ui.request_rebuild();
                    }
                });
            component_view(|ui| self.stage(ui, phase, false)).show(ui);
            row().gap(4.).wrap(true).show(ui, |ui| {
                for (index, name) in TITLES.iter().enumerate() {
                    if button(*name)
                        .key(index)
                        .font_size(11.)
                        .padding_x(8.)
                        .height(29.)
                        .background(if index == self.scene {
                            Color::Selection
                        } else {
                            Color::Panel
                        })
                        .show(ui)
                        .clicked()
                    {
                        self.select(index, now);
                        ui.request_rebuild();
                    }
                }
            });
        });
    }

    #[component]
    #[rustfmt::skip]
    fn stage(&mut self, ui: &mut Ui<'_>, phase: Option<f32>, presentation: bool) {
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
        let pinned_top = if presentation && self.scene == 0 {
            Some(27.)
        } else if presentation && self.scene == 2 {
            Some(96.)
        } else if presentation && self.scene == 9 {
            Some(35.)
        } else if presentation && self.scene == 11 {
            Some(122.)
        } else if presentation && self.scene == 14 {
            Some(109.)
        } else if presentation && self.scene == 15 {
            Some(36.)
        } else if presentation && self.scene == 6 {
            Some(94.)
        } else if !presentation && matches!(self.scene, 3 | 11) {
            Some(((preview_height - files::EXPANDED_HEIGHT) * 0.5).max(24.))
        } else {
            None
        };
        scroll().width_full().height(if presentation { viewport_height } else { 0. }).grow(1.)
            .radius(if presentation { 0. } else { 18. }).background(background).show(ui, |ui| {
                column().width_full().position(Position::Relative)
                    .min_height(if presentation { viewport_height } else { preview_height }).padding(if edge_to_edge {
                        0.
                    } else if presentation { 18. } else { 24. }).padding_top(if let Some(top) = pinned_top {
                        top
                    } else if cropped_board {
                        viewport_height * 0.27
                    } else if edge_to_edge {
                        0.
                    } else if presentation { 18. } else { 24. }).align(Align::Center)
                    .justify(if cropped_board || pinned_top.is_some() { Justify::Start } else { Justify::Center })
                    .show(ui, |ui| {
                        column().key(self.scene).width_full().max_width(if cropped_board {
                                ui.viewport_width()
                            } else if matches!(self.scene, 10 | 15) { 540. } else { 500. }).show(ui, |ui| {
                                InteractionCue::new(when, duration).show(ui, |ui| {
                                    column().width_full().align(Align::Center).show(ui, |ui| {
                                        component_view(|ui| self.scene_content(ui, phase)).show(ui);
                                    });
                                });
                            });
                        if presentation
                            && self.scene != 7
                            && let Some(elapsed) = phase
                            && !ui.display_preferences().reduce_motion
                        {
                            cursor::pointer(ui, self.scene, elapsed);
                        }
                    });
            });
    }

    #[component]
    #[rustfmt::skip]
    fn scene_content(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let scenes = self.playback_scenes.as_deref_mut().unwrap_or(&mut self.scenes);
        match self.scene {
            0 => component_view(|ui| scenes.controls.onboarding(ui, phase)).show(ui),
            1 => component_view(|ui| scenes.verification.show(ui, phase)).show(ui),
            2 => component_view(|ui| scenes.snippet.show(ui, phase, &mut self.copy)).show(ui),
            3 | 11 => component_view(|ui| scenes.files.show(ui, phase, self.scene == 11)).show(ui),
            4 => component_view(|ui| scenes.commute.show(ui, phase)).show(ui),
            5 => component_view(|ui| scenes.checkout.show(ui, phase)).show(ui),
            6 => component_view(|ui| scenes.media.show(ui, phase)).show(ui),
            7 => component_view(|ui| scenes.weather.show(ui, phase, self.presentation)).show(ui),
            8 => component_view(|ui| scenes.controls.help(ui, phase)).show(ui),
            9 => component_view(|ui| scenes.controls.plan(ui, phase)).show(ui),
            10 => component_view(|ui| scenes.board.show(ui, phase, self.presentation)).show(ui),
            12 => component_view(|ui| scenes.folders.show(ui, phase)).show(ui),
            13 => component_view(|ui| scenes.documents.chat(ui, phase)).show(ui),
            14 => component_view(|ui| scenes.credentials.show(ui, phase, &mut self.copy)).show(ui),
            15 => component_view(|ui| scenes.desk.show(ui, phase)).show(ui),
            _ => component_view(|ui| scenes.writing.show(ui, phase)).show(ui),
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

fn caption(value: &str) -> plico_tree::widgets::Text<'_> {
    text(value).font_size(12.).color(Color::Muted)
}

fn action(label: &str) -> plico_tree::widgets::Button<'_> {
    button(label).ghost().height(34.).radius(8.).font_size(13.)
}

fn primary(label: &str) -> plico_tree::widgets::Button<'_> {
    action(label)
        .background(Color::Literal(0x1c1d1b))
        .text_color(Color::Literal(0xffffff))
}

/// Ease a scripted beat without tying its progress to the render rate.
fn beat(elapsed: f32, start: f32, duration: f32) -> f32 {
    let t = ((elapsed - start) / duration).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod trajectory_tests;
