//! Retained controls and shader composition for the optical studies.

use plico::{SpringOptions, ValueChannel};
use plico_tree::prelude::*;

use super::{ART_GLASS, Playground, SEARCH_ICON, STUDIES, description, lens_values};

#[derive(Default)]
pub(crate) struct PlaygroundPage {
    pub(crate) settings: Playground,
    drop_channel: Option<ValueChannel>,
    drag: Option<(f64, f64)>,
}

impl PlaygroundPage {
    pub(crate) fn new(settings: Playground) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    #[rustfmt::skip]
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>) {
        text("Shader playground").font_size(28.).weight(700).show(ui);
        text("Light, glass and liquid motion · adapted from aaaa-zhen/glsl-playground").color(Color::Muted).show(ui);
        row().gap(8.).wrap(true).show(ui, |ui| {
            for (id, label) in STUDIES {
                let control = button(label).key(id);
                let control = if self.settings.study == id { control.primary() } else { control.ghost() };
                if control.show(ui).clicked() && self.settings.study != id {
                    self.settings.study = id.into();
                    self.drag = None;
                    self.drop_channel = None;
                    ui.request_rebuild();
                }
            }
        });
        scroll().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().gap(16.).padding_right(24.).show(ui, |ui| {
                self.controls(ui);
                column().position(Position::Relative).width_full().height(400.).shrink(0.).radius(24.).clip(true)
                    .background(Color::Literal(0x050609)).show(ui, |ui| self.study(ui));
                text(description(&self.settings.study)).color(Color::Muted).font_size(13.).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn controls(&mut self, ui: &mut Ui<'_>) {
        let settings = &mut self.settings;
        row().gap(12.).wrap(true).align(Align::Center).show(ui, |ui| {
            if button(if settings.paused { "Play" } else { "Pause" }).show(ui).clicked() {
                settings.paused = !settings.paused;
                ui.request_rebuild();
            }
            if matches!(settings.study.as_str(), "wave" | "edge") {
                text("Intensity").color(Color::Muted).show(ui);
                slider("Effect intensity", &mut settings.energy, 0.0..=1.0).width(160.).show(ui);
            }
            if matches!(settings.study.as_str(), "lens" | "search") {
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    text("Refraction").color(Color::Muted).show(ui);
                    slider("Lens refraction", &mut settings.refraction, 0.0..=60.0).width(130.).show(ui);
                });
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    text("Frost").color(Color::Muted).show(ui);
                    slider("Lens frost", &mut settings.blur, 0.0..=24.0).width(130.).show(ui);
                });
            }
            if settings.study == "search" {
                if button(if settings.drop < 0.5 { "Release drop" } else { "Attach drop" }).show(ui).clicked() {
                    settings.drop = if settings.drop < 0.5 { 1. } else { 0. };
                    ui.request_rebuild();
                }
                slider("Drop progress", &mut settings.drop, 0.0..=1.0).width(130.).show(ui);
            }
        });
    }

    #[rustfmt::skip]
    fn study(&mut self, ui: &mut Ui<'_>) {
        let paused = self.settings.paused;
        let (asset, values): (_, &[f32]) = match self.settings.study.as_str() {
            "art-glass" => (&ART_GLASS, &[]),
            "dots" => (&plico::effects::fluid_dots(), &[]),
            "lens" | "search" => {
                self.lens(ui);
                return;
            }
            "edge" => {
                column().size_full().align(Align::Center).justify(Justify::Center).gap(10.).show(ui, |ui| {
                    text("How can I help?").font_size(30.).weight(550).color(Color::Literal(0xf6f6fc)).show(ui);
                    text("Procedural light · continuous-curvature corners").font_size(13.)
                        .color(Color::Literal(0xaab3c8)).show(ui);
                });
                (
                    &plico::effects::edge_light(),
                    &[self.settings.energy as f32, 0.1],
                )
            }
            _ => (
                &plico::effects::voice_wave(),
                &[self.settings.energy as f32],
            ),
        };
        shader(asset).absolute(0., 0.).size_full().values(values).animated(true).paused(paused).show(ui)
            .expect("valid playground shader");
    }

    #[rustfmt::skip]
    fn lens(&mut self, ui: &mut Ui<'_>) {
        let searching = self.settings.study == "search";
        let (drop, active) = if searching { self.drop_progress(ui) } else { (0., false) };
        optical_backdrop(ui);
        let values = lens_values(searching, drop, self.settings.refraction as f32, self.settings.blur as f32);
        shader(&plico::effects::liquid_lens()).absolute(0., 0.).size_full().values(&values).animated(!searching)
            .paused(self.settings.paused).show(ui).expect("valid liquid lens shader");
        if searching && drop >= 0.99 && !active {
            column().absolute(0., 244.).width_full().align(Align::Center).show(ui, |ui| {
                row().width_percent(65.).height(52.).radius(26.).padding_x(18.).gap(10.).align(Align::Center)
                    .show(ui, |ui| {
                        svg(&SEARCH_ICON).size(18., 18.).color(Color::Literal(0xc8d2e3)).show(ui);
                        text_input("Search", &mut self.settings.query).borderless()
                            .background(Color::rgba(0, 0, 0, 0)).padding_zero().color(Color::Literal(0xf5f8ff))
                            .placeholder("Search anything").width(0.).grow(1.).height(44.).show(ui);
                    });
            });
        }
    }

    fn drop_progress(&mut self, ui: &mut Ui<'_>) -> (f32, bool) {
        let response = drag_area("Pull liquid drop")
            .absolute(0., 0.)
            .width_full()
            .height(90.)
            .show(ui, |_| {});
        let drop = &mut self.settings.drop;
        let now = ui.now();
        let channel = self
            .drop_channel
            .get_or_insert_with(|| ValueChannel::new(*drop as f32, now));
        if response.pressed || response.ended.is_some() {
            let (start, delta) = self.drag.get_or_insert((*drop, 0.));
            *delta += response.delta.1;
            let start = *start;
            *drop = (start + *delta / 256.).clamp(0., 1.);
            *channel = ValueChannel::new(*drop as f32, now);
            if let Some(end) = response.ended {
                self.drag = None;
                *drop = match end {
                    DragEnd::Released if *drop > 0.3 => 1.,
                    DragEnd::Released => 0.,
                    DragEnd::Cancelled => start,
                };
            }
        }
        let (value, active) = channel.sample(
            now,
            *drop as f32,
            Animation {
                spring: SpringOptions {
                    stiffness: 200.,
                    damping: 22.,
                    ..Default::default()
                },
                ..Default::default()
            },
            self.settings.paused || ui.display_preferences().reduce_motion,
        );
        if active {
            ui.request_animation_frame();
        }
        (value.clamp(0., 1.03), active)
    }
}

#[rustfmt::skip]
fn optical_backdrop(ui: &mut Ui<'_>) {
    column().absolute(0., 0.).size_full().background(Color::Literal(0xd8e6ea)).padding(28.).gap(20.).show(ui, |ui| {
        text("Plico / Optical studies").font_size(14.).weight(600).color(Color::Literal(0x244750)).show(ui);
        text("A different\npoint of view.").font_size(42.).weight(650).color(Color::Literal(0x183d48)).show(ui);
        row().gap(20.).show(ui, |ui| {
            for color in [0xff754d, 0x2578a0, 0xf5cc66, 0x4c9381] {
                box_().key(color).size(90., 90.).radius(45.).background(Color::Literal(color)).show(ui);
            }
        });
        text("REAL BACKDROP · sharp type outside, refracted detail inside").font_size(12.)
            .color(Color::Literal(0x244750)).show(ui);
    });
}
