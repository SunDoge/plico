//! Document previews, a drop stack and reusable folder artwork.

use std::time::Duration;

use plico::{PinnedRect, SpringOptions};
use plico_tree::{prelude::*, widgets::interaction::interaction_card};

use crate::demo_photos::PHOTO_LIBRARY;

use super::{action, beat};

pub(super) const DESK: Color = Color::Literal(0xeae8dc);
const INK: Color = Color::Literal(0x38372f);
const WHITE: Color = Color::Literal(0xfffefb);
const NAMES: [&str; 5] = ["Moodboard", "Brief", "Q4 budget", "Pitch", "Notes"];
const DETAILS: [&str; 5] = ["12 images", "4 pages", "3 tabs", "18 slides", "2 pages"];
const FOLDERS: [(&str, usize, u32, u32); 3] = [
    ("Brand", 12, 0xf5b692, 0xffddc9),
    ("Clients", 4, 0x88ccb9, 0xb5ede1),
    ("Archive", 31, 0xc3afe8, 0xe0d5fa),
];
const FILMED_DOCUMENTS: u8 = 0b01101;
const DROP_AT: f32 = 0.61;
const FOLDER_SPRING: SpringOptions = SpringOptions {
    duration: Duration::from_millis(225),
    bounce: 0.12,
    ..SpringOptions::SMOOTH
};

#[derive(Clone, Copy)]
struct StackPose {
    insertion: f32,
    lift: f32,
    badge: f32,
    count: u32,
    counter: f32,
}

impl StackPose {
    fn sample(age: f32, reduced: bool, count: u32) -> Self {
        if reduced {
            return Self {
                insertion: 1.,
                lift: 0.,
                badge: 0.,
                count,
                counter: 1.,
            };
        }
        let insertion = Easing::cubic_bezier(0.33, 0.22, 0.40, 1.)
            .sample(f64::from((age - 0.334) / 0.336)) as f32;
        let settle = FOLDER_SPRING.progress(Duration::from_secs_f32((age - 0.66).max(0.))) as f32;
        Self {
            insertion,
            lift: -9. * (1. - settle),
            badge: 1. - beat(age, DROP_AT - 0.045, 0.13),
            count,
            counter: beat(age, 0.54, 0.13),
        }
    }
}

#[derive(Default)]
pub(super) struct Desk {
    packed: [Option<usize>; NAMES.len()],
    selected: u8,
    last_drop: Option<(u8, usize)>,
    drop_started: Option<Duration>,
}

impl Desk {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let scripted = phase.is_some();
        let done = phase.is_some_and(|p| p >= DROP_AT);
        let moving = phase.is_some() && !done;
        let reduce_motion = ui.display_preferences().reduce_motion;
        let now = ui.now();
        let running_drop = self.drop_started.map(|start| now.saturating_sub(start).as_secs_f32());
        if !scripted && !reduce_motion && running_drop.is_some_and(|age| age < 0.64) {
            ui.request_animation_frame();
        }
        let mut destination = None;
        let mut undo = false;
        let recorded_drop = phase.filter(|_| done).map(|_| (FILMED_DOCUMENTS, 1));
        let last_drop = recorded_drop.or(self.last_drop);

        interaction_card(514.).height(464.).padding(0.).gap(0.).elevation(Elevation::NONE).background(DESK)
            .position(Position::Relative).show(ui, |ui| {
                row().width_full().height(49.).padding_x(14.).gap(9.).align(Align::Center)
                    .translate(0., -9.).show(ui, |ui| {
                        text("Desk").font_size(12.).weight(700).color(INK).show(ui);
                        if let Some((files, folder)) = last_drop {
                            fmt!(
                        "{} files moved to {}",
                        files.count_ones(),
                        FOLDERS[folder].0
                    ).font_size(10.).color(Color::Literal(0x767367)).show(ui);
                            if action("Undo").height(24.).padding_x(7.).font_size(10.)
                                .background(Color::Literal(0xe1dfd3)).show(ui).clicked()
                            {
                                undo = true;
                            }
                        } else if moving {
                            text("Moving 3 files").font_size(10.).color(Color::Literal(0x767367)).show(ui);
                        }
                    });

                drag_drop_scope::<usize, _>(ui, |ui| {
                    row().width_full().height(166.).padding_x(12.).gap(7.).show(ui, |ui| {
                        for (i, name) in NAMES.into_iter().enumerate() {
                            let removed = self.packed[i].is_some()
                                || (scripted && FILMED_DOCUMENTS & (1 << i) != 0);
                            let selected = self.selected & (1 << i) != 0;
                            column().key(i).width(0.).grow(1.).gap(6.).align(Align::Center).show(ui, |ui| {
                                if removed {
                                    box_().size(79., 107.).radius(5.).border(1., Color::Literal(0xe3e0d3))
                                        .show(ui);
                                    text(name).font_size(10.).color(Color::Literal(0xb8b5a9)).show(ui);
                                    text(DETAILS[i]).font_size(9.).color(Color::Literal(0xb8b5a9)).show(ui);
                                } else {
                                    drag_source(i).show(ui, |ui| {
                                        component_view(|ui| paper(ui, Some(i), 79., 107.)).show(ui);
                                    });
                                    if action(name).height(23.).padding_x(4.).font_size(10.)
                                        .background(if selected { Color::Literal(0xd0dfd4) } else { DESK })
                                        .text_color(INK).show(ui).clicked()
                                    {
                                        self.selected ^= 1 << i;
                                        ui.request_rebuild();
                                    }
                                    text(DETAILS[i]).font_size(9.).color(Color::Literal(0x807d6f)).show(ui);
                                }
                            });
                        }
                    });
                    spacer().height(14.).show(ui);
                    row().width_full().height(162.).padding_x(13.).gap(10.).translate(0., 7.).show(ui, |ui| {
                        for (index, (name, base, rear, front)) in
                            FOLDERS.into_iter().enumerate()
                        {
                            let loaded = self.packed.iter().filter(|&folder| *folder == Some(index)).count()
                                + if index == 1 && (done || scripted && !reduce_motion) { 3 } else { 0 };
                            let stack = if let Some(age) = phase {
                                (index == 1 && (!reduce_motion || done))
                                    .then(|| StackPose::sample(age, reduce_motion, 3))
                            } else if let Some((files, folder)) = last_drop
                                && folder == index
                            {
                                let age = running_drop.unwrap_or(1.) + 0.38;
                                Some(StackPose::sample(age, reduce_motion, files.count_ones()))
                            } else {
                                (loaded > 0).then(|| StackPose::sample(1., true, 0))
                            };
                            let (node, clicked) = column().key(index).width(0.).grow(1.).height_full()
                                .translate(0., stack.map_or(0., |pose| pose.lift)).position(Position::Relative)
                                .show_id(ui, |ui| {
                                component_view(|ui| {
                                    folder_tile(ui, name, base + loaded, rear, front, stack)
                                }).show(ui)
                            });
                            if let Some(doc) = drop_target_for::<usize>(ui, node).dropped {
                                let bit = 1 << doc;
                                let files = if self.selected & bit != 0 { self.selected } else { bit };
                                destination = Some((files, index));
                            } else if clicked.inner && self.selected != 0 {
                                destination = Some((self.selected, index));
                            }
                        }
                    });
                });
            });

        if phase.is_none() {
            if undo {
                if let Some((files, _)) = self.last_drop.take() {
                    self.drop_started = None;
                    for (i, folder) in self.packed.iter_mut().enumerate() {
                        if files & (1 << i) != 0 {
                            *folder = None;
                        }
                    }
                    ui.request_rebuild();
                }
            } else if let Some((files, index)) = destination {
                for (i, folder) in self.packed.iter_mut().enumerate() {
                    if files & (1 << i) != 0 {
                        *folder = Some(index);
                    }
                }
                self.last_drop = Some((files, index));
                self.drop_started = Some(now);
                self.selected &= !files;
                ui.request_rebuild();
            }
        }
    }
}

#[component]
#[rustfmt::skip]
fn folder_tile(
    ui: &mut Ui<'_>,
    name: &str,
    count: usize,
    rear: u32,
    front: u32,
    stack: Option<StackPose>,
) -> bool {
    let mut clicked = false;
    column().size_full().position(Position::Relative).show(ui, |ui| {
        column().absolute(0., 18.).width(Length::Percent(46.)).height(25.).radius(8.)
            .background(Color::Literal(rear)).show(ui, |_| {});
        column().absolute(0., 31.).width_full().height(113.).radius(12.).background(Color::Literal(rear))
            .show(ui, |_| {});
        for slot in 0..3 {
            column().key(slot).absolute(
                Length::Percent(9. + 18. * slot as f32),
                18. + 5. * slot as f32,
            ).width(58.).height(73.).show(ui, |ui| {
                component_view(|ui| paper(ui, None, 58., 73.)).show(ui);
            });
        }
        if let Some(pose) = stack {
            column().absolute(Length::Percent(19.), 0.).width(100.).height_full().show(ui, |ui| {
                component_view(|ui| drop_stack(ui, pose)).show(ui);
            });
        }
        column().absolute(0., 62.).width_full().height(84.).radius(10.).clip(true).show(ui, |ui| {
            let _ = backdrop_blur(BackdropBlur {
                radius: 8.,
                tint: Color::Literal(front),
                tint_opacity: 0.36,
            }).absolute(0., 0.).size_full().show(ui);
            #[cfg(not(target_arch = "wasm32"))]
            let _ = shader(&plico::shader_asset!(
                "../../assets/shaders/interaction/folder-shell.wgsl"
            )).absolute(0., 0.).size_full().values(&[
                ((front >> 16) & 255) as f32 / 255.,
                ((front >> 8) & 255) as f32 / 255.,
                (front & 255) as f32 / 255.,
            ]).show(ui);
            row().absolute(0., 57.).width_full().height(24.).padding_x(10.).align(Align::Center).show(ui, |ui| {
                text(name).font_size(11.).weight(620).color(INK).grow(1.).show(ui);
                if let Some(pose) = stack.filter(|pose| pose.count != 0) {
                    let before = count.saturating_sub(pose.count as usize).to_string();
                    numeric_text(&count.to_string(), false).at_progress(&before, pose.counter)
                        .font_size(10.).color(Color::Literal(0x706d60)).show(ui);
                } else {
                    fmt!("{count}").font_size(10.).color(Color::Literal(0x706d60)).show(ui);
                }
            });
        });
        clicked = button_base(name).absolute(0., 18.).width_full().height(128.).show(ui).clicked();
    });
    clicked
}

#[component]
#[rustfmt::skip]
fn drop_stack(ui: &mut Ui<'_>, pose: StackPose) {
    let end = [0., -10., 100., 112.];
    let scale = 1.06 - 0.06 * pose.insertion;
    let shown = [
        0.,
        -69. + 59. * pose.insertion,
        end[2] * scale,
        end[3] * scale,
    ];
    let Some(placement) = PinnedRect::new(end, shown) else {
        return;
    };
    column().pinned_rect(placement).show(ui, |ui| {
        for (slot, x, y) in [(0, 2., 0.), (1, 8., 8.)] {
            column().key(slot).absolute(x, y).width(68.).height(98.).show(ui, |ui| {
                component_view(|ui| paper(ui, None, 68., 98.)).show(ui);
            });
        }
        column().absolute(18., 16.).width(71.).height(94.).padding(5.).gap(3.).radius(4.).background(WHITE)
            .elevation(Elevation::SUBTLE).show(ui, |ui| {
                image(PHOTO_LIBRARY[1].1).width_full().height(52.).fit(ImageFit::Cover).radius(1.).show(ui);
                row().width_full().height(25.).gap(3.).show(ui, |ui| {
                    image(PHOTO_LIBRARY[2].1).width(0.).grow(1.).height_full().fit(ImageFit::Cover).show(ui);
                    image(PHOTO_LIBRARY[3].1).width(0.).grow(1.).height_full().fit(ImageFit::Cover).show(ui);
                });
            });
        if pose.badge > 0.005 {
            column().absolute(79., 8.).size(20., 20.).radius(10.).align(Align::Center).justify(Justify::Center)
                .opacity(pose.badge).border(1., Color::Literal(0xf8f7f1))
                .background(Color::Literal(0x292924)).show(ui, |ui| {
                    text(pose.count.to_string()).font_size(10.).color(WHITE).semantic_hidden().show(ui);
                });
        }
    });
}

#[component]
#[rustfmt::skip]
fn paper(ui: &mut Ui<'_>, document: Option<usize>, width: f32, height: f32) {
    column().size(width, height).padding(width * 0.09).gap(4.).radius(4.).clip(true).background(WHITE)
        .border(1., Color::Literal(0xe7e3d9)).elevation(Elevation::SUBTLE).show(ui, |ui| {
            for i in 0..if document == Some(1) {
                8
            } else if document == Some(0) { 3 } else { 7 } {
                box_().key(i).width(Length::Percent(if i % 3 == 2 { 76. } else { 100. })).height(1.)
                    .background(Color::Literal(0xdedbd2)).show(ui);
            }
            if let Some(i) = document.filter(|&i| matches!(i, 0 | 1 | 3)) {
                if i == 1 {
                    column().width_full().height(43.).radius(3.).clip(true)
                        .background(Color::Literal(0x65a5ad)).show(ui, |ui| {
                            #[cfg(not(target_arch = "wasm32"))]
                            let _ = shader(&plico::shader_asset!(
                        "../../assets/shaders/interaction/swatches.wgsl"
                    )).size_full().values(&[3.]).show(ui);
                            #[cfg(target_arch = "wasm32")]
                            let _ = ui;
                        });
                } else {
                    image(PHOTO_LIBRARY[i + 1].1).width_full().height(if height > 80. { 54. } else { 36. })
                        .fit(ImageFit::Cover).radius(3.).show(ui);
                }
            }
        });
}
