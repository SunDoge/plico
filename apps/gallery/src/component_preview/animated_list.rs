//! Add, shuffle, sort and remove keyed rows while their layout changes.
//! @family Motion
//! MyGO examples/gallery/main.go at 2b2ff53d (MIT), "A list that moves".

use plico_tree::prelude::*;

const COLORS: [u32; 5] = [0x2563eb, 0x16a34a, 0xd97706, 0xdb2777, 0x7c3aed];
const ROW: f32 = 52.;
const VIEWPORT: f32 = 320.;
const TOOLBAR: f32 = 36.;
const GAP: f32 = 8.;

enum Action {
    Add,
    Shuffle,
    Sort,
    Remove(u64),
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (vec![1_u64, 2, 3], 4_u64, 739_u64),
        |(items, next, seed), ui| {
            let mut action = None;
            let timing = Animation::tween(Duration::from_millis(250), Easing::EaseInOut);
            ui.animated_list(
                items.iter().map(|&id| (id, ROW)),
                timing,
                |ui, height, rows| {
                    let viewport = height.min(VIEWPORT);
                    // Center the toolbar and list together using the sampled extent. A stable outer layout
                    // avoids re-rounding the group's center as the rows animate.
                    let top = (VIEWPORT - viewport) * 0.5;
                    column().width_full().max_width(360.).height(TOOLBAR + GAP + VIEWPORT).show(ui, |ui| {
                        column().width_full().gap(GAP).translate(0., top).show(ui, |ui| {
                            control_row(8.).height(TOOLBAR).show(ui, |ui| {
                                button("Add").on_click(|| action = Some(Action::Add)).show(ui);
                                let disabled = items.len() < 2;
                                button("Shuffle").disabled(disabled).on_click(|| action = Some(Action::Shuffle))
                                    .show(ui);
                                button("Sort").disabled(disabled).on_click(|| action = Some(Action::Sort))
                                    .show(ui);
                            });
                            scroll().size(FULL, viewport).show(ui, |ui| {
                                column().size(FULL, height).position(Position::Relative).shrink(0.).clip(true)
                                    .radius(8.).border(1., Color::Border).show(ui, |ui| {
                                    for frame in rows {
                                        let id = frame.key;
                                        let scale = 0.9 + 0.1 * frame.presence;
                                        column().key(id).absolute(0., 0.).translate(0., frame.offset)
                                            .size(FULL, frame.extent).clip(true).scale(scale)
                                            .opacity(frame.presence).background(Color::Panel)
                                            .show(ui, |ui| {
                                            control_row(10.).size(FULL, ROW - 1.).padding([8., 10.])
                                                .show(ui, |ui| {
                                                box_().square(10.).radius(5.)
                                                    .background(Color::Literal(
                                                    COLORS
                                                        [(id % 5) as usize],
                                                )).show(ui);
                                                fmt!("Item {id}").grow(1.).show(ui);
                                                button("Remove").aria_label(format!(
                                                    "Remove item {id}"
                                                )).disabled(frame.exiting).on_click(|| {
                                                    action = Some(Action::Remove(id))
                                                }).show(ui);
                                            });
                                            box_().height(1.).shrink(0.).background(Color::Border)
                                                .show(ui);
                                        });
                                    }
                                });
                            });
                            if items.is_empty() {
                                text("No items: add some.").color(Color::Muted).show(ui);
                            }
                        });
                    });
                },
            );
            match action {
                Some(Action::Add) => {
                    let id = *next;
                    let position = (id % (items.len() as u64 + 1)) as usize;
                    items.insert(position, id);
                    *next += 1;
                }
                Some(Action::Shuffle) => {
                    let mut rng = fastrand::Rng::with_seed(*seed);
                    let before = items.clone();
                    while *items == before {
                        rng.shuffle(items);
                    }
                    *seed = rng.get_seed();
                }
                Some(Action::Sort) => items.sort_unstable(),
                Some(Action::Remove(id)) => items.retain(|&item| item != id),
                None => return,
            }
            ui.request_rebuild();
        },
    );
}
