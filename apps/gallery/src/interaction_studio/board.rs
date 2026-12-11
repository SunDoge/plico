//! Multi-select browser tabs and a retained group above the material board.

use std::time::Duration;

use plico_tree::prelude::*;

use super::action;

const DARK: Color = Color::Literal(0x1c1d20);
const WHITE: Color = Color::Literal(0xf1f1f3);
const MUTED: Color = Color::Literal(0xa6a8b0);
const SITES: [(&str, &str, u32); 5] = [
    ("Reading", "▣", 0xc75d61),
    ("Inspiration", "✦", 0x66cdab),
    ("Materials", "◈", 0xc57689),
    ("References", "▦", 0x739bf2),
    ("Archive", "▰", 0x8a7bc0),
];

#[derive(Default)]
pub(super) struct Board {
    selected: u8,
    grouped: u8,
    morphing_group: u8,
}

impl Board {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>, presentation: bool) {
        let (selected, group) = phase.map_or((self.selected, self.grouped), |p| {
            let selected = if p < 0.68 {
                0b00010
            } else if p < 1.09 { 0b00110 } else { 0b01110 };
            if p < 1.55 { (selected, 0) } else { (0, selected) }
        });
        let reduced = ui.display_preferences().reduce_motion;
        let moving_group = phase.map_or(self.morphing_group, |_| group);
        let (morph, group_alpha, selection_alpha) = if let Some(p) = phase {
            if reduced {
                (
                    f32::from(group != 0),
                    f32::from(group != 0),
                    f32::from(group == 0),
                )
            } else {
                let time = Duration::from_secs_f32(p.max(0.));
                ui.timeline(
                    TimelineOptions {
                        seek: Some(time),
                        duration: Some(Duration::from_millis(1867)),
                        ..Default::default()
                    },
                    |_, t| {
                        let ms = Duration::from_millis;
                        (
                            t.tween_at(Tween::new(0., 1., ms(245)).easing(group_curve()), at_time(ms(1550))),
                            t.tween_at(Tween::new(0., 1., ms(145)).easing(Easing::EaseInOut), at_time(ms(1610))),
                            t.tween_at(Tween::new(1., 0., ms(110)).easing(Easing::EaseInOut), at_time(ms(1525))),
                        )
                    },
                )
            }
        } else {
            let morph = ui.animate_to(
                f32::from(group != 0),
                Animation {
                    spring: SpringOptions {
                        duration: Duration::from_millis(285),
                        ..SpringOptions::SMOOTH
                    },
                    ..Animation::SMOOTH
                },
            ).clamp(0., 1.);
            (
                morph,
                ((morph - 0.25) / 0.75).clamp(0., 1.),
                (1. - 3. * morph).max(0.),
            )
        };
        let count = (selected | group).count_ones();
        let mut toggle = None;
        let mut ungroup = false;
        let mut create = false;
        column().width_full().max_width(if presentation { ui.viewport_width() } else { 574. })
            .height(if presentation { ui.viewport_size()[1] * 0.73 + 1. } else { 382. })
            .radius(if presentation { 0. } else { 12. }).clip(true).background(DARK).show(ui, |ui| {
                row().width_full().height(34.).padding_x(5.).align(Align::Center).background(Color::Literal(0x16171b))
                    .show(ui, |ui| {
                        tab_chip("Q4 mood", "◈  Q4 mood", 103., false, 0x282a30).show(ui);
                        spacer().width(5.).show(ui);
                        tab_chip("Japan trip", "▱  Japan trip   4", 113., true, 0x244da1).show(ui);
                        for (i, (name, icon, tint)) in SITES.into_iter().enumerate() {
                            let bit = 1 << i;
                            if morph > 0. && moving_group.trailing_zeros() as usize == i {
                                column().width(93. * morph).height(23.).padding_left(5. * morph).clip(true)
                                    .show(ui, |ui| {
                                        let clicked = tab_chip(
                                            "Ungroup tabs",
                                            "⌄  Q4 launch",
                                            88.,
                                            true,
                                            0x235445,
                                        ).opacity(group_alpha).disabled(group == 0 || group_alpha < 0.25).show(ui)
                                            .clicked();
                                        ungroup = group != 0 && clicked;
                                    });
                            }
                            spacer().key(("tab gap", i)).width(5.).show(ui);
                            let marked = (selected | group) & bit != 0;
                            let width = if moving_group & bit != 0 { 41. - 10. * morph } else { 41. };
                            if tab_chip(name, icon, width, marked, 0x202126).key(i).text_color(Color::Literal(tint))
                                .show(ui).clicked()
                                && group & bit == 0
                            {
                                toggle = Some(bit);
                            }
                        }
                        spacer().grow(1.).show(ui);
                        spacer().width(5.).show(ui);
                        action("＋").height(24.).width(24.).padding(0.).text_color(MUTED).show(ui);
                    });
                row().width_full().height(31.).gap(6.).padding_x(8.).align(Align::Center)
                    .background(Color::Literal(0x232429)).show(ui, |ui| {
                        text("‹   ↻").font_size(11.).color(MUTED).show(ui);
                        column().height(22.).grow(1.).padding_x(10.).radius(8.).justify(Justify::Center)
                            .background(Color::Literal(0x191a1d)).show(ui, |ui| {
                                text("◇  moodboard.app/q4").font_size(10.).color(MUTED).show(ui);
                            });
                        box_().size(18., 18.).radius(9.).border(1., DARK).background(Color::Literal(0xd7e7f6)).show(ui);
                    });
                row().width_full().height(44.).gap(8.).padding_x(8.).align(Align::Center).show(ui, |ui| {
                    column().width(118.).gap(3.).show(ui, |ui| {
                        text("Moodboard").font_size(15.).weight(650).color(WHITE).show(ui);
                        text("Light and colour · 24 references").font_size(8.).color(MUTED).show(ui);
                    });
                    if count > 0 && selection_alpha > 0. {
                        row().height(29.).padding_x(7.).gap(6.).align(Align::Center).radius(8.)
                            .border(1., Color::Literal(0x36373b)).background(Color::Literal(0x2b2c30))
                            .opacity(selection_alpha).show(ui, |ui| {
                                let count_label = [
                                    "",
                                    "1 tab selected",
                                    "2 tabs selected",
                                    "3 tabs selected",
                                    "4 tabs selected",
                                    "5 tabs selected",
                                ];
                                let label = text(count_label[count as usize]).font_size(10.).color(WHITE);
                                if group != 0 {
                                    label.semantic_hidden().show(ui);
                                } else {
                                    label.show(ui);
                                }
                                if action("Group tabs").height(22.).padding_x(6.).font_size(10.).text_color(WHITE)
                                    .background(Color::Literal(0x414349)).disabled(count < 2 || group != 0).show(ui)
                                    .clicked()
                                {
                                    create = true;
                                }
                            });
                    }
                    spacer().grow(1.).show(ui);
                    avatar_stack(ui);
                });
                material_grid(ui);
            });
        if phase.is_none() {
            if create {
                self.grouped |= self.selected;
                self.morphing_group = self.grouped;
                self.selected = 0;
                ui.request_rebuild();
            } else if ungroup {
                self.selected |= self.grouped;
                self.grouped = 0;
                ui.request_rebuild();
            } else if let Some(bit) = toggle {
                self.selected ^= bit;
                ui.request_rebuild();
            }
        }
    }
}

fn group_curve() -> Easing {
    Easing::cubic_bezier(0.32, 0.02, 0.22, 1.)
}

fn tab_chip<'a>(
    name: &'a str,
    label: &'a str,
    width: f32,
    selected: bool,
    color: u32,
) -> plico_tree::widgets::Button<'a> {
    action(label)
        .aria_label(name)
        .width(width)
        .height(23.)
        .padding(0.)
        .font_size(10.)
        .text_color(WHITE)
        .background(Color::Literal(if selected && color == 0x202126 {
            0x234038
        } else {
            color
        }))
        .border(
            f32::from(selected && color == 0x202126),
            Color::Literal(0x397e65),
        )
}

#[component]
fn avatar_stack(ui: &mut Ui<'_>) {
    row().gap(1.).align(Align::Center).show(ui, |ui| {
        for tint in [0xcbe3dd, 0xdcd6ef, 0xefcfbd] {
            box_()
                .key(tint)
                .size(16., 16.)
                .radius(8.)
                .background(Color::Literal(tint))
                .show(ui);
        }
    });
}

#[component]
#[rustfmt::skip]
fn material_grid(ui: &mut Ui<'_>) {
    row().width_full().gap(6.).show(ui, |ui| {
        for (index, (size, samples)) in [
            (0.66, &[0.][..]),
            (1.04, &[2., 3.]),
            (1.01, &[4.]),
            (1.06, &[6., 7.]),
        ].into_iter().enumerate()
        {
            column().key(index).width(0.).grow(size).gap(6.).show(ui, |ui| {
                for (position, &sample) in samples.iter().enumerate() {
                    let height = if samples.len() == 1 {
                        255.
                    } else if position == 0 { 112. } else { 137. };
                    column().key(position).width_full().height(height).radius(8.).clip(true)
                        .background(Color::Literal([0xd8d3c8, 0xca874b, 0xd8d6cf, 0xc1c7a6][index])).show(ui, |ui| {
                            #[cfg(not(target_arch = "wasm32"))]
                            let _ = shader(&plico::shader_asset!(
                            "../../assets/shaders/interaction/swatches.wgsl"
                        )).size_full().values(&[sample]).show(ui);
                            #[cfg(target_arch = "wasm32")]
                            let _ = (sample, ui);
                        });
                }
            });
        }
    });
}
