//! The material comparison, blur laboratory and custom WGSL studies.

use plico::BoxShadow;
use plico_tree::{prelude::*, widgets::inset_shadow};

use super::{BLUR_DETAIL, Effects, GlassControls, ORB, STRIPES, WIND};

impl Effects {
    #[rustfmt::skip]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>) {
        text("WGSL effects").font_size(28.).weight(700).show(ui);
        text("Three MyGO-inspired GPU surfaces: frosted glass, an assistant orb and a flowing wind field.")
            .color(Color::Muted).show(ui);
        scroll().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(24.).gap(14.).show(ui, |ui| {
                self.parameters(ui);
                self.material_preview(ui);
                text("LIQUID GLASS · framework material: curved-edge refraction, frost and rim lighting").font_size(11.)
                    .color(Color::Muted).show(ui);
                shadow_examples(ui);
                blur_examples(ui);
                self.shader_studies(ui);
                self.controls.show_retained(ui, self.paused);
                text("WGSL · injected clock · read_backdrop for the pane · MyGO liquid-glass, chat-glow and wind")
                    .font_size(11.).color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn parameters(&mut self, ui: &mut Ui<'_>) {
        row().gap(12.).wrap(true).align(Align::Center).show(ui, |ui| {
            if button(if self.paused { "Resume" } else { "Pause" }).ghost().show(ui).clicked() {
                self.paused = !self.paused;
                ui.request_rebuild();
            }
            text("Frost").font_size(12.).color(Color::Muted).show(ui);
            slider("Glass frost", &mut self.frost, 0.0..=1.0).step(0.05).width(110.).show(ui);
            text("Bend").font_size(12.).color(Color::Muted).show(ui);
            slider("Glass bend", &mut self.bend, 0.0..=40.0).step(1.).width(110.).show(ui);
            text("Sheen").font_size(12.).color(Color::Muted).show(ui);
            slider("Glass sheen", &mut self.sheen, 0.0..=1.0).step(0.05).width(110.).show(ui);
        });
        row().gap(10.).wrap(true).align(Align::Center).show(ui, |ui| {
            for (name, profile) in [
                ("Custom", "custom"),
                ("Regular", "regular"),
                ("Clear", "clear"),
                ("Lens", "lens"),
            ] {
                ui.keyed(profile, |ui| {
                    if liquid::material_button(ui, name, LiquidGlass::regular(), self.glass_style == profile, true,
                        None) {
                        self.glass_style = profile.into();
                        ui.request_rebuild();
                    }
                });
            }
            text("Pane clarity").font_size(12.).color(Color::Muted).show(ui);
            slider("Pane clarity", &mut self.clarity, 0.0..=1.0).step(0.05).width(140.).show(ui);
        });
    }

    #[rustfmt::skip]
    fn material_preview(&self, ui: &mut Ui<'_>) {
        let material = match self.glass_style.as_str() {
            "regular" => LiquidGlass {
                clarity: self.clarity as f32,
                ..LiquidGlass::regular()
            },
            "clear" => LiquidGlass {
                clarity: self.clarity as f32,
                ..LiquidGlass::clear()
            },
            "lens" => LiquidGlass::lens(),
            _ => LiquidGlass::default(),
        };
        let lens = self.glass_style == "lens";
        let pane = LiquidGlass {
            frost: self.frost as f32,
            refraction: self.bend as f32 / 24.,
            rim: self.sheen as f32,
            animated: !self.paused,
            ..material
        };
        column().width_full().height(300.).shrink(0.).clip(true).radius(24.).background(Color::Literal(0x3c4045))
            .show(ui, |ui| {
                box_().absolute(-50., -70.).size(280., 280.).radius(140.).background(Color::Literal(0xcbbfb3)).show(ui);
                box_().absolute(150., 30.).size(240., 240.).radius(120.).background(Color::Literal(0x96aaa9)).show(ui);
                box_().absolute(300., 160.).size(280., 280.).radius(140.).background(Color::Literal(0xa4a2af)).show(ui);
                column().size_full().padding(if lens { 24. } else { 0. }).show(ui, |ui| {
                    column().width_full().grow(1.).padding(28.).gap(4.).radius(24.).show(ui, |ui| {
                        glass_surface(ui, pane, 24., 1.).expect("valid glass pane shader");
                        let background = ui.theme().with_alpha(Color::Panel, 0.94);
                        column().width(360.).max_width(Length::Percent(100.)).padding(18.).gap(12.).radius(20.)
                            .background(background).elevation(Elevation::CONTROL).show(ui, |ui| {
                                text("Material preview").font_size(24.).weight(650).show(ui);
                                text("Sharp controls over a scene-backed surface.").font_size(13.)
                                    .color(Color::Muted).show(ui);
                                row().gap(8.).wrap(true).show(ui, |ui| {
                                    liquid::material_button(ui, "Continue", material, true, true,
                                        Some(Elevation::CONTROL));
                                    liquid::material_button(ui, "Secondary", material, false, true,
                                        Some(Elevation::SUBTLE));
                                    liquid::material_button(ui, "Unavailable", material, false, false, None);
                                });
                            });
                    });
                });
            });
    }

    #[rustfmt::skip]
    fn shader_studies(&mut self, ui: &mut Ui<'_>) {
        row().width_full().shrink(0.).gap(16.).align(Align::Stretch).show(ui, |ui| {
            shader_card(0x171126).show(ui, |ui| {
                caption(ui, "Assistant orb", "chat-glow orb.kage · glass, drifting blobs, specular rim",
                    Color::Literal(0xf4f1ff), Color::Literal(0xb8b3d6));
                column().width_full().height(224.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    shader(&ORB).size(208., 208.).values(&[self.energy as f32]).animated(true)
                        .paused(self.paused).show(ui).expect("valid orb shader");
                });
                shader_controls().show(ui, |ui| {
                    text("Energy").font_size(12.).color(Color::Literal(0xb8b3d6)).show(ui);
                    slider("Orb energy", &mut self.energy, 0.0..=1.0).step(0.05).width(0.).grow(1.).show(ui);
                });
            });
            shader_card(0x0b1424).show(ui, |ui| {
                caption(ui, "Wind field", "wind.kage · warped noise, luminous ribbons, drifting sparkles",
                    Color::Literal(0xe6f6ff), Color::Literal(0x9db9cc));
                shader(&WIND).width_full().height(200.).values(&[self.glow as f32, self.hue as f32]).animated(true)
                    .paused(self.paused).show(ui).expect("valid wind shader");
                shader_controls().show(ui, |ui| {
                    text("Glow").font_size(12.).color(Color::Literal(0x9db9cc)).show(ui);
                    slider("Wind glow", &mut self.glow, 0.0..=1.0).step(0.05).width(0.).grow(1.).show(ui);
                    text("Hue").font_size(12.).color(Color::Literal(0x9db9cc)).show(ui);
                    slider("Wind hue", &mut self.hue, -0.5..=0.5).step(0.05).width(0.).grow(1.).show(ui);
                });
            });
        });
    }
}

#[rustfmt::skip]
fn shadow_examples(ui: &mut Ui<'_>) {
    row().width_full().shrink(0.).gap(12.).show(ui, |ui| {
        for (label, spread) in [("Soft inset", 0.), ("Recessed surface", 1.)] {
            column().key(label).width(0.).grow(1.).height(76.).padding(16.).radius(16.).background(Color::Panel)
                .show(ui, |ui| {
                    inset_shadow(BoxShadow {
                        offset_x: 0.,
                        offset_y: 2.,
                        blur: 10.,
                        spread,
                        color: Color::Literal(0x152438),
                        opacity: 0.18,
                    }).absolute(0., 0.).size_full().radius(16.).show(ui);
                    text(label).weight(550).font_size(13.).show(ui);
                    text("Inner depth · continuous corners").color(Color::Muted).font_size(11.).show(ui);
                });
        }
    });
}

#[rustfmt::skip]
fn blur_examples(ui: &mut Ui<'_>) {
    row().width_full().shrink(0.).gap(12.).show(ui, |ui| {
        for (label, sigma) in [
            ("Sparse samples · aliases", 0.),
            ("Prefiltered blur · preserved average", 8.),
        ] {
            column().key(label).width(0.).grow(1.).gap(6.).show(ui, |ui| {
                text(label).font_size(12.).color(Color::Muted).show(ui);
                column().width_full().height(64.).radius(12.).clip(true).show(ui, |ui| {
                    shader(&STRIPES).absolute(0., 0.).size_full().show(ui).expect("valid stripes shader");
                    let blur = BLUR_DETAIL.prefilter_backdrop(sigma);
                    shader(&blur).absolute(0., 0.).size_full().show(ui).expect("valid blur shader");
                });
            });
        }
    });
}

fn shader_card(background: u32) -> plico_tree::widgets::Flex {
    column()
        .width(0.)
        .grow(1.)
        .height(320.)
        .clip(true)
        .radius(18.)
        .background(Color::Literal(background))
}

fn shader_controls() -> plico_tree::widgets::Flex {
    row().shrink(0.).padding_x(16.).gap(8.).align(Align::Center)
}

#[rustfmt::skip]
fn caption(ui: &mut Ui<'_>, title: &str, note: &str, title_color: Color, note_color: Color) {
    column().shrink(0.).padding(16.).gap(4.).show(ui, |ui| {
        text(title).font_size(17.).weight(650).color(title_color).show(ui);
        text(note).font_size(11.).color(note_color).ellipsis(true).show(ui);
    });
}

impl GlassControls {
    #[rustfmt::skip]
    fn show_retained(&mut self, ui: &mut Ui<'_>, paused: bool) {
        use liquid::ActionState;
        liquid::card().width_full().show(ui, |ui| {
            row().align(Align::Center).gap(12.).show(ui, |ui| {
                text("Liquid controls").font_size(18.).weight(650).show(ui);
                liquid::badge_with_speed("Live", 52., if paused { 0. } else { 0.4 }).show(ui);
            });
            liquid::tabs(ui, &mut self.tab, &["Overview", "Details", "Activity"], 88.);
            row().wrap(true).align(Align::Center).gap(12.).show(ui, |ui| {
                liquid::glass_checkbox(ui, "Show labels", &mut self.checked);
                liquid::glass_switch(ui, "Highlight", &mut self.enabled);
                liquid::glass_slider(ui, "Intensity", &mut self.level, 0.0..=100., 1., 164.);
            });
            row().wrap(true).align(Align::Center).gap(8.).show(ui, |ui| {
                let (label, status) = if self.applied {
                    ("Applied", ActionState::Success)
                } else {
                    ("Apply", ActionState::Idle)
                };
                let mut changed = liquid::action_button(ui, label, status);
                self.applied |= changed;
                let (label, status) = if self.confirmed {
                    ("Confirmed", ActionState::Success)
                } else {
                    ("Slide to confirm", ActionState::Idle)
                };
                let confirmed = liquid::slide_to_confirm(ui, label, status, 204.);
                changed |= confirmed;
                self.confirmed |= confirmed;
                liquid::button_group(false).show(ui, |ui| {
                    if liquid::group_item(ui, "Reset action") {
                        changed |= self.applied;
                        self.applied = false;
                    }
                    liquid::group_separator(ui, false);
                    if liquid::group_item(ui, "Reset slide") {
                        changed |= self.confirmed;
                        self.confirmed = false;
                    }
                });
                if changed {
                    ui.request_rebuild();
                }
            });
            ui.local(
                || [false; 2],
                |open, ui| {
                    row().wrap(true).gap(10.).show(ui, |ui| {
                        liquid::select(
                            ui,
                            "Mode",
                            &mut self.mode,
                            &[
                                SelectOption::new("regular", 0, "Regular glass"),
                                SelectOption::new("clear", 1, "Clear glass"),
                            ],
                            150.,
                        );
                        if liquid::dropdown_menu(ui, "Actions", &mut open[0],
                            &[MenuItem::new("reset", "Reset intensity")]).is_some()
                        {
                            self.level = 0.;
                            ui.request_rebuild();
                        }
                        liquid::popover(ui, "Selection details", &mut open[1], |ui| {
                            text_fmt(format_args!("Intensity: {:.0}%", self.level)).show(ui);
                        });
                    });
                },
            );
        });
    }
}
