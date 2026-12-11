//! A keyed file list that folds a deletion into its own undo control.

use std::time::Duration;

use plico_tree::{
    prelude::*,
    widgets::interaction::{UndoRemoval, interaction_card},
};

use super::{action, beat, caption, heading};

const ITEMS: [(&str, &str, &str, u32); 4] = [
    (
        "Brand guidelines.pdf",
        "2.4 MB · Edited by Mia",
        "PDF",
        0xf5ddd8,
    ),
    ("Landing page v3.fig", "12 MB · 2h ago", "FIG", 0xeae2fa),
    ("Moodboard.png", "8.1 MB · Edited by Ellie", "PNG", 0xdbe9fa),
    ("Q4 budget.xlsx", "86 KB · Yesterday", "XLS", 0xd9eddf),
];
const DEMO_BATCH: u8 = 0b0111;
const ALL: u8 = 0b1111;
const ROW: f32 = 57.;
const STRIP: f32 = 60.;
pub(super) const EXPANDED_HEIGHT: f32 = 13. * 2. + 30. + 6. + ROW * ITEMS.len() as f32;
const DELETE_AT: f32 = 0.108;
const UNDO_AT: f32 = 1.263;
const FOLD_SPRING: SpringOptions = SpringOptions {
    duration: Duration::from_millis(430),
    bounce: 0.34,
    ..SpringOptions::SMOOTH
};

#[derive(Clone, Copy)]
struct BeforeDelete {
    removed: u8,
    selected: u8,
}

#[derive(Default)]
pub(super) struct Files {
    selected: u8,
    removed: u8,
    batch: u8,
    undo: Option<UndoRemoval<BeforeDelete>>,
}

impl Files {
    #[component]
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>, phase: Option<f32>, recent: bool) {
        let now = ui.now();
        if self.undo.as_ref().is_some_and(|undo| now >= undo.expires()) {
            self.undo = None;
        }
        if let Some(undo) = &self.undo {
            ui.request_rebuild_at(undo.expires());
        }
        let reduced = ui.display_preferences().reduce_motion;
        let demo = phase.is_some() && recent;
        let demo_deleted = phase.is_some_and(|age| recent && (DELETE_AT..UNDO_AT).contains(&age));
        let batch = if demo { DEMO_BATCH } else { self.batch };
        let removed = if demo {
            if demo_deleted { DEMO_BATCH } else { 0 }
        } else {
            self.removed
        };
        let selected = match phase {
            Some(_) if demo_deleted => 0,
            Some(_) if recent => DEMO_BATCH,
            Some(age) => 0b0001 | (u8::from(age > 0.40) << 1) | (u8::from(age > 0.75) << 2),
            None => self.selected,
        };
        let strip_available = if demo { demo_deleted } else { self.undo.is_some() };
        let (fold, strip) = if let Some(age) = phase {
            if demo && !reduced {
                let fold = if age >= UNDO_AT {
                    1. - spring_progress(age - UNDO_AT, 1.)
                } else {
                    spring_progress(age - DELETE_AT, 6.)
                };
                (fold, fold)
            } else {
                let current = f32::from(demo_deleted);
                (current, current)
            }
        } else {
            let animation = Animation {
                spring: FOLD_SPRING,
                ..Animation::SMOOTH
            };
            (
                ui.animate_to_keyed("file fold", f32::from(batch & removed != 0), animation),
                ui.animate_to_keyed("undo strip", f32::from(strip_available), animation),
            )
        };
        let strip_ink = if let Some(age) = phase.filter(|_| demo && !reduced) {
            let enter = Easing::cubic_bezier(0.09, 0.61, 0.28, 1.);
            enter.sample(f64::from((age - DELETE_AT) / 0.21)) as f32
                * (1. - beat(age, UNDO_AT + 0.012, 0.24))
        } else {
            strip.clamp(0., 1.)
        };
        let layer_progress = fold.clamp(0., 1.);
        let motion_accent = 4. * layer_progress * (1. - layer_progress);
        let earlier = removed & !batch;
        let before = (ALL & !earlier).count_ones() as f32 * ROW;
        let after = (ALL & !(earlier | batch)).count_ones() as f32 * ROW;
        let row_stack_height = before + (after - before) * fold;
        let body_height = row_stack_height + STRIP * strip;
        let selected_count = selected.count_ones();
        let folder_header = demo_deleted || phase.is_none() && recent && selected_count == 0;
        let mut restore = false;
        interaction_card(382.).padding(13.).gap(6.).radius(13.).show(ui, |ui| {
            row().width_full().height(30.).gap(7.).align(Align::Center).show(ui, |ui| {
                if folder_header {
                    let remaining_count = (ALL & !removed).count_ones();
                    row().grow(1.).gap(6.).align(Align::Center).show(ui, |ui| {
                        heading("Recent files").font_size(14.).show(ui);
                        fmt!("{remaining_count}").font_size(13.).color(Color::Muted).show(ui);
                    });
                    if demo {
                        caption("View all").font_size(10.).show(ui);
                    } else if action("Restore all").height(26.).font_size(11.).disabled(!strip_available)
                        .show(ui).clicked()
                    {
                        restore = true;
                    }
                } else {
                    let name = if selected_count == 0 {
                        "Files".into()
                    } else {
                        format!("{selected_count} selected")
                    };
                    heading(&name).font_size(14.).grow(1.).show(ui);
                    let delete_bg = if selected_count == 0 {
                        Color::Surface
                    } else if ui.theme().surface == Theme::dark().surface {
                        Color::Rgba(0xef444428)
                    } else {
                        Color::Literal(0xfce9e7)
                    };
                    if button_base("Delete").height(26.).padding_x(10.).radius(8.).background(delete_bg)
                        .disabled(selected_count == 0).show_children(ui, |ui| {
                            row().gap(4.).align(Align::Center).show(ui, |ui| {
                                icon(&crate::icons::TRASH).size(11., 11.).color(Color::Danger).show(ui);
                                text("Delete").font_size(11.).weight(550).color(Color::Danger).semantic_hidden()
                                    .show(ui);
                            });
                        }).clicked()
                        && phase.is_none()
                    {
                        self.batch = self.selected;
                        self.undo = Some(UndoRemoval::new(
                            BeforeDelete {
                                removed: self.removed,
                                selected: self.selected,
                            },
                            now,
                            Duration::from_secs(6),
                        ));
                        self.removed |= self.selected;
                        self.selected = 0;
                        ui.request_rebuild();
                    }
                }
            });

            column().width_full().height(body_height).position(Position::Relative).clip(true).show(ui, |ui| {
                let mut open_index = 0.;
                let mut parked_index = 0.;
                let mut stack_index = 0.;
                for (index, &(name, detail, kind, color)) in ITEMS.iter().enumerate() {
                    let bit = 1 << index;
                    if earlier & bit != 0 {
                        continue;
                    }
                    let member = batch & bit != 0;
                    let hidden = removed & bit != 0;
                    let open_y = open_index * ROW;
                    open_index += 1.;
                    let (parked_y, width, inset, opacity) = if member {
                        let layer = stack_index;
                        stack_index += 1.;
                        (
                            6. * layer,
                            100. - 4. * layer * layer_progress,
                            2. * layer * layer_progress,
                            1. - beat(layer_progress, 0.38, 0.62),
                        )
                    } else {
                        let y = parked_index * ROW;
                        parked_index += 1.;
                        (y, 100., 0., 1.)
                    };
                    if member && hidden && fold >= 0.995 {
                        continue;
                    }
                    let y = open_y
                        + (parked_y - open_y) * fold
                        + if member { 0. } else { STRIP * strip };
                    let row_checked = selected & bit != 0 || member && hidden;
                    column().key(index).absolute(Length::Percent(inset), y).width(Length::Percent(width))
                        .height(52. + if member { 6. * layer_progress } else { 0. })
                        .radius(8. + 5. * layer_progress).clip(true).opacity(opacity).background(
                        if member && demo && ui.theme().surface != Theme::dark().surface {
                            Color::Literal(0xedeeec)
                        } else if row_checked { Color::Surface } else { Color::Panel },
                    ).show(ui, |ui| {
                        let pose = FileRowPose {
                            checked: row_checked,
                            interactive: phase.is_none() && !hidden,
                            ink: if member && demo { 1. - 0.54 * motion_accent } else { 1. },
                        };
                        if component_view(|ui| {
                            file_row(ui, name, detail, kind, color, pose)
                        }).show(ui)
                        {
                            self.selected ^= bit;
                            ui.request_rebuild();
                        }
                    });
                }
                if strip_available || strip_ink > 0.005 {
                    restore |= component_view(|ui| {
                        undo_strip(ui, batch.count_ones(), layer_progress, strip_ink,
                            phase.is_none() && strip_available, &mut self.undo)
                    }).show(ui);
                }
            });
        });
        if restore && let Some(previous) = self.undo.take().and_then(|undo| undo.restore(now)) {
            self.removed = previous.removed;
            self.selected = previous.selected;
            ui.request_rebuild();
        }
    }
}

struct FileRowPose {
    checked: bool,
    interactive: bool,
    ink: f32,
}

#[component]
#[rustfmt::skip]
fn file_row(
    ui: &mut Ui<'_>,
    name: &str,
    detail: &str,
    kind: &str,
    color: u32,
    FileRowPose {
        mut checked,
        interactive,
        ink,
    }: FileRowPose,
) -> bool {
    let mut changed = false;
    row().size_full().align(Align::Center).gap(8.).padding_x(7.).opacity(ink).show(ui, |ui| {
        if interactive {
            changed = checkbox(name, &mut checked).indicator_only().show(ui).changed();
        } else {
            column().size(20., 20.).radius(5.).border(1., Color::Border).align(Align::Center)
                .justify(Justify::Center).background(if checked { Color::Foreground } else { Color::Panel })
                .show(ui, |ui| {
                    if checked {
                        text("✓").font_size(11.).color(Color::Panel).semantic_hidden().show(ui);
                    }
                });
        }
        column().size(32., 30.).radius(7.).background(Color::Literal(color)).align(Align::Center)
            .justify(Justify::Center).show(ui, |ui| {
                text(kind).font_size(9.).weight(650).color(Color::Literal(0x30333d)).show(ui);
            });
        column().grow(1.).gap(2.).show(ui, |ui| {
            text(name).font_size(13.).weight(600).show(ui);
            caption(detail).font_size(11.).show(ui);
        });
    });
    changed
}

#[component]
#[rustfmt::skip]
fn undo_strip(
    ui: &mut Ui<'_>,
    count: u32,
    fold: f32,
    opacity: f32,
    interactive: bool,
    undo: &mut Option<UndoRemoval<BeforeDelete>>,
) -> bool {
    let separation = 3. + 77. * fold * (1. - fold);
    for (depth, inset) in [(2, 5.), (1, 2.5)] {
        column().key(depth).absolute(Length::Percent(inset), depth as f32 * separation)
            .width(Length::Percent(100. - 2. * inset)).height(57.).radius(14.).background(Color::Literal(0x2c2d29))
            .opacity(opacity * (0.49 - depth as f32 * 0.09)).show(ui, |_| {});
    }
    row().absolute(0., 0.).width_full().height(57.).padding(10.).radius(13.).gap(7.).align(Align::Center)
        .background(Color::Literal(0x1c1d1b)).opacity(opacity).show(ui, |ui| {
            fmt!("{count} file{} deleted", if count == 1 { "" } else { "s" }).font_size(13.)
                .color(Color::Literal(0xffffff)).grow(1.).show(ui);
            let restore = action("Undo").background(Color::Literal(0xf3f3ef)).text_color(Color::Literal(0x191a18))
                .height(28.).show(ui).clicked();
            let dismiss = action("").aria_label("Dismiss").icon(&crate::icons::TRASH).icon_size(14.)
                .text_color(Color::Literal(0xf47167)).background(Color::Literal(0x402e2d)).size(30., 28.).show(ui)
                .clicked();
            if interactive && dismiss {
                *undo = None;
                ui.request_rebuild();
            }
            interactive && restore
        }).inner
}

fn spring_progress(elapsed: f32, velocity: f32) -> f32 {
    SpringOptions {
        velocity,
        ..FOLD_SPRING
    }
    .progress(Duration::from_secs_f32(elapsed.max(0.))) as f32
}
