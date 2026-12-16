//! Coordinated timeline, spring and shared-node studies using the retained API.

mod timeline;

use std::time::Duration;

use plico::{Localizer, SpringOptions};
use plico_tree::prelude::*;

use crate::{AURORA, i18n, icons};

#[derive(Default)]
pub(crate) struct MotionPage {
    moved: bool,
    expanded: bool,
    sprung: bool,
    timeline: timeline::Intro,
    pub(crate) shader_settings: ShaderSettings,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ShaderSettings {
    paused: bool,
    exposure: f64,
}

impl MotionPage {
    #[rustfmt::skip]
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let l = i18n::catalog(language);
        text(l.text("motion-studies", "Motion studies")).font_size(28.).weight(700).show(ui);
        text(l.text(
            "motion-description",
            "One state change. Dimensions, spacing, color and opacity move together.",
        )).color(Color::Muted).show(ui);
        scroll().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(24.).gap(20.).show(ui, |ui| {
                self.shared_element(ui, l);
                self.layout_tween(ui, l);
                self.spring(ui, l);
                study_card(16.).show(ui, |ui| {
                    text("Timeline").font_size(17.).weight(650).show(ui);
                    self.timeline.show(ui);
                });
            });
        });
        self.shader_demo(ui, l);
    }

    #[rustfmt::skip]
    fn shared_element(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        study_card(12.).show(ui, |ui| {
            study_header(
                ui,
                l.text("shared-element", "Shared element").as_ref(),
                |ui| {
                    if button(l.text("move-shared-element", "Move element")).show(ui).clicked() {
                        self.moved = !self.moved;
                        ui.request_rebuild();
                    }
                },
            );
            let progress = ui.animate_to(f32::from(self.moved), Animation::SNAPPY);
            let w = 84. + 36. * progress;
            let h = 56. + 24. * progress;
            row().width_full().height(100.).gap(16.).show(ui, |ui| {
                for right in [false, true] {
                    box_().key(right).width(0.).height_full().grow(1.).radius(10.).background(Color::Surface).show(ui);
                }
                // The two hosts split the space after their gap. Keep the tile's
                // declaration identity while it moves between their centers.
                column().absolute(Length::Percent(25. + 50. * progress), 50.)
                    .translate(8. * progress - 4. - w * 0.5, -h * 0.5).size(w, h).radius(8.).background(Color::Accent)
                    .align(Align::Center).justify(Justify::Center)
                    .group(l.text("shared-element", "Shared element")).show(ui, |ui| {
                        svg(&icons::LAYERS).size(20., 20.).color(Color::OnAccent).show(ui);
                    });
            });
        });
    }

    #[rustfmt::skip]
    fn layout_tween(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        study_card(20.).show(ui, |ui| {
            study_header(ui, "Layout + style", |ui| {
                if button("Animate layout").primary().font_size(12.).show(ui).clicked() {
                    self.expanded = !self.expanded;
                    ui.request_rebuild();
                }
            });
            let (width, height, padding, radius, background, opacity) = if self.expanded {
                (320., 110., 22., 24., Color::Literal(0x2259c9), 1.)
            } else {
                (200., 62., 12., 8., Color::Literal(0x207e99), 0.7)
            };
            let animation = Animation::tween(Duration::from_millis(240), Easing::EaseInOut);
            column().height(150.).justify(Justify::Center).show(ui, |ui| {
                column().size(width, height).padding(padding).radius(radius).background(background).opacity(opacity)
                    .animate_layout(animation).animate_style(animation).clip(true)
                    .group("Animated layout").show(ui, |ui| {
                        ui.animate_positions(animation, |ui| {
                            text(l.text("a-little-more-room", "A little more room.")).font_size(17.).weight(600)
                                .color(Color::Literal(0xffffff)).show(ui);
                        });
                    });
            });
            text(if self.expanded {
                l.text("expanded-tween", "Expanded / 240 ms")
            } else {
                l.text("compact-tween", "Compact / 240 ms")
            }).font_size(12.).color(Color::Muted).show(ui);
        });
    }

    #[rustfmt::skip]
    fn spring(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        study_card(20.).show(ui, |ui| {
            study_header(
                ui,
                l.text("spring-physics", "Spring physics").as_ref(),
                |ui| {
                    if button(l.text("animate-spring", "Animate spring")).primary().font_size(12.).show(ui).clicked() {
                        self.sprung = !self.sprung;
                        ui.request_rebuild();
                    }
                },
            );
            let width = ui.animate_to(
                if self.sprung { 320. } else { 200. },
                Animation {
                    spring: SpringOptions {
                        mass: 1.,
                        stiffness: 170.,
                        damping: 14.,
                        precision: 0.001,
                        ..SpringOptions::default()
                    },
                    ..Animation::default()
                },
            );
            column().height(150.).justify(Justify::Center).show(ui, |ui| {
                column().size(width, 78.).radius(12.).background(Color::Accent)
                    .group("Spring width").show(ui, |ui| {
                        text(l.text("overshoot-then-settle", "Overshoot, then settle.")).font_size(15.).weight(600)
                            .color(Color::OnAccent).show(ui);
                    });
            });
            text(if self.sprung { l.text("spring-out", "Sprung / out") } else { l.text("spring-in", "Sprung / in") })
                .font_size(12.).color(Color::Muted).show(ui);
        });
    }

    #[rustfmt::skip]
    fn shader_demo(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        column().padding(16.).gap(10.).radius(12.).background(Color::Panel).show(ui, |ui| {
            row().gap(8.).align(Align::Center).wrap(true).show(ui, |ui| {
                text(l.text("custom-shader", "Custom shader")).font_size(17.).weight(650).grow(1.).show(ui);
                text(l.text("exposure", "Exposure")).font_size(12.).color(Color::Muted).show(ui);
                slider("Exposure", &mut self.shader_settings.exposure, -1.0..=1.0).step(0.05).width(120.)
                    .show(ui);
                let label = if self.shader_settings.paused {
                    l.text("resume-shader", "Resume shader")
                } else {
                    l.text("pause-shader", "Pause shader")
                };
                if button(label).ghost().font_size(12.).show(ui).clicked() {
                    self.shader_settings.paused = !self.shader_settings.paused;
                    ui.request_rebuild();
                }
            });
            shader(&AURORA).width_full().height(110.).values(&[(0.8 + self.shader_settings.exposure * 0.7) as f32])
                .animated(true).paused(self.shader_settings.paused).show(ui).expect("valid aurora shader");
            text(l.text(
                "native-gpu-surface-injected-clock-retained-resources",
                "Native GPU surface · injected clock · retained resources",
            )).font_size(11.).color(Color::Muted).show(ui);
        });
    }
}

fn study_card(gap: f32) -> plico_tree::widgets::Flex {
    column()
        .padding(20.)
        .gap(gap)
        .radius(14.)
        .background(Color::Panel)
}

#[rustfmt::skip]
fn study_header(ui: &mut Ui<'_>, title: &str, action: impl FnOnce(&mut Ui<'_>)) {
    row().justify(Justify::SpaceBetween).align(Align::Center).gap(8.).show(ui, |ui| {
        text(title).font_size(17.).weight(650).grow(1.).show(ui);
        action(ui);
    });
}
