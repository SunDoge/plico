//! The two Liquid Glass exhibitions share their original specimens and pacing.

use std::time::Duration;

use plico::{ContentTransition, LoopPhase};
use plico_tree::prelude::*;

use super::{PANEL_HEIGHT, PANELS, Showcase, TILES};

mod artwork;
mod controls;
use artwork::*;
use controls::*;

const GAP: f32 = 16.;

#[derive(Default)]
struct State {
    playback: Option<Playback>,
    manual: Panels,
}

struct Playback {
    start: Duration,
    phase: Option<LoopPhase>,
    demo: Showcase,
    panels: Panels,
}

impl Playback {
    fn new(now: Duration) -> Self {
        Self {
            start: now,
            phase: None,
            demo: Showcase::default(),
            panels: Panels::default(),
        }
    }

    fn advance(&mut self, ui: &mut Ui<'_>) -> Option<u64> {
        let first = self.start + Duration::from_millis(300);
        let now = ui.now();
        let phase = if now < first {
            ui.request_rebuild_at(first);
            None
        } else {
            let elapsed = now.saturating_sub(first).as_millis();
            let within = elapsed % 3750;
            let (index, next) = if within < 2800 { (0, 2800) } else { (1, 3750) };
            ui.request_rebuild_at(first + Duration::from_millis((elapsed - within + next) as u64));
            Some(LoopPhase {
                index,
                cycle: (elapsed / 3750) as u64,
            })
        };
        let pulse = phase
            .filter(|phase| phase.index == 0)
            .map(|phase| phase.cycle);
        if self.phase != phase {
            let active = pulse.is_some();
            super::trace_autoplay_phase(phase);
            self.phase = phase;
            self.demo.playing = false;
            self.demo.deployed = false;
            self.demo.deployment_due = active.then(|| now + Duration::from_millis(1400));
            self.demo.tab = if active { 3 } else { 1 };
            self.demo.brightness = if active { 82. } else { 40. };
            self.demo.notifications = !active;
            self.demo.remember = !active;
            self.demo.remember_circle = active;
            self.demo.confirmed = active;
            self.demo.delivery = if active { usize::MAX } else { 1 };
            self.demo.alarm_reset = None;
        }
        pulse
    }
}

#[derive(Default)]
struct Panels {
    distance: ContentTransition<usize>,
    more: Popup,
    options: Popup,
    actions: Popup,
    reminder: Popup,
    palette: bool,
    cloth: crate::cloth::RetainedCloth,
}

impl Panels {
    fn manual_menu_open(&self) -> bool {
        [&self.more, &self.options, &self.actions, &self.reminder]
            .iter()
            .any(|popup| popup.open && popup.preview.is_none())
    }
}

#[derive(Default)]
struct Popup {
    open: bool,
    preview: Option<u64>,
}

impl Popup {
    fn preview(&mut self, token: Option<u64>) {
        if token == self.preview {
            return;
        }
        if self.preview.is_some() {
            self.open = false;
        }
        if !self.open {
            self.preview = token;
            self.open = token.is_some();
        }
    }
}

impl Showcase {
    #[track_caller]
    pub fn show_retained(
        &mut self,
        ui: &mut Ui<'_>,
        width: f32,
        wall: bool,
        heading: &str,
        autoplay_label: &str,
    ) {
        ui.local(State::default, |state, ui| {
            self.show_exhibition(ui, state, width.max(1.), wall, heading, autoplay_label);
        });
    }

    #[rustfmt::skip]
    fn show_exhibition(
        &mut self,
        ui: &mut Ui<'_>,
        state: &mut State,
        width: f32,
        wall: bool,
        heading: &str,
        autoplay_label: &str,
    ) {
        let dark = ui.theme().is_dark();
        let stage = Color::Literal(if dark { 0x121315 } else { 0xececee });
        let columns = if !wall {
            if width >= 640. { 2 } else { 1 }
        } else if width >= 1360. {
            4
        } else if width >= 1010. {
            3
        } else if width >= 660. { 2 } else { 1 };
        let tile_width = ((width - GAP * (columns - 1) as f32) / columns as f32).max(1.);
        column().size_full().gap(GAP).show(ui, |ui| {
            if wall {
                let reduced = ui.display_preferences().reduce_motion;
                let mut playing = state.playback.is_some() && !reduced;
                row().width_full().gap(12.).wrap(true).align(Align::Center).justify(Justify::SpaceBetween)
                    .show(ui, |ui| {
                        text(heading).font_size(if columns == 1 { 28. } else { 36. }).weight(650).show(ui);
                        checkbox(autoplay_label, &mut playing).disabled(reduced).show(ui);
                    });
                if playing {
                    state.playback.get_or_insert_with(|| Playback::new(ui.now()));
                } else {
                    state.playback = None;
                }
            }
            let (demo, panels, pulse) = if let Some(playback) = state.playback.as_mut() {
                playback.demo.clock_readout = self.clock_readout;
                playback.demo.card_date = self.card_date;
                let pulse = playback.advance(ui);
                (&mut playback.demo, &mut playback.panels, pulse)
            } else {
                (&mut *self, &mut state.manual, None)
            };
            scroll().width_full().height(0.).min_height(0.).grow(1.).gap(GAP).show(ui, |ui| {
                if !wall {
                    column().width_full().height(190.).gap(12.).align(Align::Center).justify(Justify::Center)
                        .show(ui, |ui| {
                            text("Glass that bends the page.").font_size(if columns == 2 { 48. } else { 30. })
                                .weight(650).show(ui);
                            text("Liquid Glass components for Plico").color(Color::Muted).show(ui);
                        });
                    column().width_full().height(if columns == 2 { 520. } else { 360. }).radius(28.)
                        .background(stage).clip(true).show(ui, |ui| {
                            column().grow(1.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                                column().size(width.min(520.), 280.).align(Align::Center)
                                    .justify(Justify::Center).show(ui, |ui| {
                                        grid_backdrop(ui, dark);
                                        play(ui, demo, None);
                                    });
                            });
                            column().padding_x(28.).padding_bottom(24.).gap(4.).show(
                                ui,
                                |ui| {
                                    text("Button").font_size(19.).weight(600).show(ui);
                                    text("Swells under the pointer, bends the page behind it.").color(Color::Muted)
                                        .show(ui);
                                },
                            );
                        });
                }
                let tiles = if wall { &PANELS[..] } else { &TILES[..] };
                for lane in tiles.chunks(columns) {
                    row().key(lane[0]).width_full().gap(GAP).shrink(0.).show(ui, |ui| {
                        for &title in lane {
                            let height = if wall {
                                PANEL_HEIGHT
                            } else if columns == 2 || title == "Slide to Confirm" { 420. } else { 280. };
                            column().key(title).width(tile_width).min_width(0.).height(height).shrink(0.)
                                .radius(28.).background(stage).show(ui, |ui| {
                                    let preview = if pulse.is_some()
                                        && !panels.manual_menu_open()
                                        && ui.in_view(1., Edges::all(0.))
                                    {
                                        pulse
                                    } else {
                                        None
                                    };
                                    column().width_full().height(0.).min_height(0.).grow(1.).gap(10.)
                                        .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                                            if matches!(
                                        title,
                                        "Button"
                                            | "Select"
                                            | "Dropdown Menu"
                                            | "Popover"
                                            | "Button Group"
                                    ) {
                                                grid_backdrop(ui, dark);
                                            }
                                            match title {
                                                "Button" => play(ui, demo, pulse),
                                                "Glass Reflection" => {
                                                    reflection(ui, &mut panels.palette)
                                                }
                                                "Cloth Photo" => {
                                                    panels.cloth.show(ui, stage)
                                                }
                                                "Card" => weather(ui, tile_width,
                                                    if wall { 220. } else { 288. }, demo),
                                                _ => controls(ui, title, demo, panels, preview, tile_width,
                                                    wall),
                                            }
                                        });
                                    column().width_full().padding_x(if wall { 20. } else { 28. })
                                        .padding_bottom(if wall { 16. } else { 24. }).show(ui, |ui| {
                                            text(title).font_size(if wall { 16. } else { 19. }).weight(600)
                                                .show(ui);
                                        });
                                });
                        }
                    });
                }
            });
            if let Some(playback) = state.playback.as_mut()
                && let Some(link) = playback.demo.card_link.take()
            {
                self.card_link = Some(link);
            }
        });
    }
}
