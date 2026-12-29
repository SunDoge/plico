//! Document cover picker with a shared preview and time-driven import.

use plico::ImageAsset;
use plico_tree::{
    prelude::*,
    widgets::interaction::{interaction_card, photo_reveal},
};

use crate::demo_photos::PHOTO_LIBRARY;

use super::{action, caption, primary};

static COAST: ImageAsset =
    ImageAsset::new(include_bytes!("../../assets/interaction/coast-street.webp"));

#[derive(plico::Defaults)]
pub(super) struct MediaPicker {
    #[initial("Japan, on film".into())]
    title: String,
    #[initial(2)]
    selected: usize,
    import_run: u64,
    saved: bool,
}

impl MediaPicker {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>) {
        let photos = [
            ("woodland.jpg", PHOTO_LIBRARY[3].1),
            PHOTO_LIBRARY[2],
            ("coast-street.jpg", &COAST),
            PHOTO_LIBRARY[1],
        ];
        let selected = if phase.is_some() { 2 } else { self.selected };
        let reduced = ui.reduced_motion();
        let playback = phase.is_some();
        let total = Duration::from_millis(if playback { 1825 } else { 1000 });
        let seek = phase.map(super::phase_time).or_else(|| (self.import_run == 0).then_some(total));
        let pose = ui.timeline(
            TimelineOptions {
                run: self.import_run,
                duration: Some(total),
                seek,
                non_motion: true,
                ..Default::default()
            },
            |_, timeline| import_pose(timeline, playback, reduced),
        );
        let importing = pose.progress < 1.;
        interaction_card(420.).height(355.).padding(0.).gap(0.).radius(14.).clip(true).show(ui, |ui| {
            control_row(3.).size(FULL, 31.).padding_x(11.).show(ui, |ui| {
                caption("Projects /").show(ui);
                text("Japan, on film").font_size(10.).weight(650).grow(1.).show(ui);
                caption(if self.saved { "Saved" } else { "Draft" }).show(ui);
            });
            divider().show(ui);
            row().width_full().grow(1.).show(ui, |ui| {
                column().width(117.).shrink(1.).min_width(80.).padding(8.).gap(4.)
                    .background(Color::Surface).show(ui, |ui| {
                        text("▱  Japan trip").font_size(10.).weight(650).show(ui);
                        text("Drive · 4 photos").font_size(9.).color(Color::Muted).show(ui);
                        for line in 0..2 {
                            row().key(line).width_full().gap(4.).show(ui, |ui| {
                                for offset in 0..2 {
                                    let i = 2 * line + offset;
                                    let (name, photo) = photos[i];
                                    button_base("").aria_label(name).key(name).flex_width().height(36.).padding(0.)
                                        .radius(4.).child(
                                        image(photo).size_full().fit(ImageFit::Cover).radius(4.)
                                            .opacity(if i == selected && importing { 0.52 } else { 1. }),
                                    ).on_click(|| {
                                        self.selected = i;
                                        self.import_run =
                                            self.import_run.wrapping_add(1).max(1);
                                        self.saved = false;
                                    }).show(ui);
                                }
                            });
                        }
                    });
                column().flex_width().min_width(0.).padding(10.).gap(5.).show(ui, |ui| {
                    caption("Title").show(ui);
                    text_input("Project title", &mut self.title).size(FULL, 24.).font_size(10.).show(ui);
                    row().width_full().show(ui, |ui| {
                        caption("Cover").grow(1.).show(ui);
                        text("Shown at the top of the project page").font_size(9.).color(Color::Muted).show(ui);
                    });
                    column().size(FULL, 159.).position(Position::Relative).radius(6.).clip(true).center()
                        .background(Color::Surface).show(ui, |ui| {
                            photo_reveal(ui, photos[selected].1, pose.extent, pose.saturation, Color::Surface);
                            if importing && pose.badge > 0.005 {
                                column().absolute(7., 129.).padding_x(8.).height(20.).radius(12.)
                                    .opacity(pose.badge).justify(Justify::Center).background(Color::Panel)
                                    .child(text("Importing").font_size(9.)).show(ui);
                            }
                        });
                    control_row(6.).size(FULL, 34.).show(ui, |ui| {
                        image(photos[selected].1).size(27., 25.).fit(ImageFit::Cover).radius(4.).show(ui);
                        column().grow(1.).gap(0.).show(ui, |ui| {
                            text(photos[selected].0).font_size(10.).weight(650).show(ui);
                            text(if importing { "2.8 MB · Importing from Drive…" } else { "2.8 MB · Drive" })
                                .font_size(9.).color(Color::Muted).show(ui);
                            if importing {
                                row().size(FULL, 2.).radius(1.).background(Color::Border).child(
                                    box_().size(
                                        Length::Percent(100. * pose.progress),
                                        FULL,
                                    ).radius(1.).background(Color::Muted),
                                ).show(ui);
                            }
                        });
                        if importing {
                            fmt!("{:.0}%", 100. * pose.progress).font_size(10.).color(Color::Muted).show(ui);
                        }
                    });
                    row().width_full().justify(Justify::End).gap(4.).show(ui, |ui| {
                        action("Cancel").height(24.).font_size(10.).on_click(|| *self = Self::default())
                            .show(ui);
                        primary("Save").height(24.).font_size(10.).disabled(importing)
                            .on_click(|| self.saved = true).show(ui);
                    });
                });
            });
        });
    }
}

struct ImportPose {
    extent: f32,
    saturation: f32,
    progress: f32,
    badge: f32,
}

fn import_pose(
    timeline: &mut plico::TimelinePass<'_>,
    playback: bool,
    reduced: bool,
) -> ImportPose {
    let ms = Duration::from_millis;
    let extent = timeline.tween_at(
        Tween::new(0., 1., ms(230)).easing(Easing::cubic_bezier(0.214, 0.178, 0.308, 1.)),
        at_time(Duration::ZERO),
    );
    let wash = timeline.tween_at(
        Tween::new(1., 0.20, ms(260)).easing(Easing::EaseOut),
        at_time(Duration::ZERO),
    );
    let recover = timeline.tween_at(
        Tween::new(0., 1., ms(if playback { 235 } else { 285 })).easing(Easing::EaseInOut),
        at_time(ms(if playback { 1260 } else { 665 })),
    );
    let progress = timeline.tween_at(
        Tween::new(0., 1., ms(if playback { 1250 } else { 1000 })).easing(Easing::Linear),
        at_time(ms(if playback { 575 } else { 0 })),
    );
    let badge = timeline.tween_at(
        Tween::new(0., 1., ms(if playback { 120 } else { 0 })).easing(Easing::EaseOut),
        at_time(ms(if playback { 495 } else { 0 })),
    );
    ImportPose {
        extent: if reduced { 1. } else { extent },
        saturation: if reduced {
            1.
        } else {
            wash + (1. - wash) * recover
        },
        progress,
        badge,
    }
}
