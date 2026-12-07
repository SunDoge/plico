//! Add, shuffle, sort and remove keyed rows while their layout changes.
//! @family Motion
//! MyGO examples/gallery/main.go at 2b2ff53d (MIT), "A list that moves".

use std::time::Duration;

use plico_tree::prelude::*;

const COLORS: [u32; 5] = [0x2563eb, 0x16a34a, 0xd97706, 0xdb2777, 0x7c3aed];
const ROW: f32 = 52.;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (vec![1_u64, 2, 3], 4_u64, 739_u64),
        |(items, next, seed), ui| {
            let mut removed = None;
            let mut changed = false;
            column().width_full().max_width(360.).gap(8.).show(ui, |ui| {
                row().gap(8.).show(ui, |ui| {
                    if button("Add").show(ui).clicked() {
                        let id = *next;
                        let pos = (id % (items.len() as u64 + 1)) as usize;
                        items.insert(pos, id);
                        *next = id + 1;
                        changed = true;
                    }
                    let disabled = items.len() < 2;
                    if button("Shuffle").disabled(disabled).show(ui).clicked() {
                        let mut rng = fastrand::Rng::with_seed(*seed);
                        let before = items.clone();
                        while *items == before {
                            rng.shuffle(items);
                        }
                        *seed = rng.get_seed();
                        changed = true;
                    }
                    if button("Sort").disabled(disabled).show(ui).clicked() {
                        items.sort_unstable();
                        changed = true;
                    }
                });
                let timing = Animation::tween(Duration::from_millis(250), Easing::EaseInOut);
                ui.animated_list(
                    items.iter().map(|&id| (id, ROW)),
                    timing,
                    |ui, height, rows| {
                        scroll().max_height(320.).width_full().show(ui, |ui| {
                            column().width_full().height(height).position(Position::Relative).shrink(0.).clip(true)
                                .radius(8.).border(1., Color::Border).show(ui, |ui| {
                                for frame in rows {
                                    let id = frame.key;
                                    let scale = 0.9 + 0.1 * frame.presence;
                                    column().key(id).absolute(0., 0.).translate(0., frame.offset).width_full()
                                        .height(frame.extent).clip(true).scale(scale).opacity(frame.presence)
                                        .background(Color::Panel).show(ui, |ui| {
                                        row().height(ROW - 1.).width_full().padding_x(10.).padding_y(8.)
                                            .gap(10.).align(Align::Center).show(ui, |ui| {
                                            column().width(10.).height(10.).radius(5.)
                                                .background(Color::Literal(
                                                COLORS[(id % 5) as usize],
                                            )).show(ui, |_| {});
                                            fmt!("Item {id}").grow(1.).show(ui);
                                            if button("Remove").aria_label(format!(
                                                "Remove item {id}"
                                            )).disabled(frame.exiting).show(ui).clicked()
                                            {
                                                removed = Some(id);
                                            }
                                        });
                                        column().height(1.).shrink(0.).background(Color::Border)
                                            .show(ui, |_| {});
                                    });
                                }
                            });
                        });
                    },
                );
                if items.is_empty() {
                    text("No items: add some.").color(Color::Muted).show(ui);
                }
            });
            if let Some(id) = removed {
                items.retain(|&item| item != id);
                changed = true;
            }
            if changed {
                ui.request_rebuild();
            }
        },
    );
}
