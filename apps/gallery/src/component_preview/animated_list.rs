//! Add, shuffle, sort and remove keyed rows while their layout changes.
//! @family Motion
//! MyGO examples/gallery/main.go at 2b2ff53d (MIT), "A list that moves".
use plico::{Animation, Easing, prelude::*};
use std::time::Duration;

const COLORS: [u32; 5] = [0x2563eb, 0x16a34a, 0xd97706, 0xdb2777, 0x7c3aed];
const ROW: f32 = 52.;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let items = cx.state(|| vec![1_u64, 2, 3]);
    let next = cx.state(|| 4_u64);
    let seed = cx.state(|| 739_u64);
    let mut removed = None;
    column(cx).width_percent(100.).max_width(360.).gap(8) + |cx| {
        row(cx).gap(8) + |cx| {
            if button(cx).text("Add").clicked() {
                let id = next.get();
                items.update(|ids| ids.insert((id % (ids.len() as u64 + 1)) as usize, id));
                next.set(id + 1);
            }
            let disabled = items.read().len() < 2;
            if button(cx).text("Shuffle").disabled(disabled).clicked() {
                let mut rng = fastrand::Rng::with_seed(seed.get());
                items.update(|ids| {
                    let before = ids.clone();
                    while *ids == before {
                        rng.shuffle(ids);
                    }
                });
                seed.set(rng.get_seed());
            }
            if button(cx).text("Sort").disabled(disabled).clicked() {
                items.update(|ids| ids.sort_unstable());
            }
        };
        let ids = items.read();
        let timing = Animation::tween(Duration::from_millis(250), Easing::EaseInOut);
        scroll(cx).max_height(320.).width_percent(100.) + |cx| {
            cx.animated_list(
                "rows",
                ids.iter().map(|&id| (id, ROW)),
                timing,
                |cx, height, rows| {
                    column(cx).width_percent(100.).height(height).position(Position::Relative).shrink(0.)
                        .clip(true).radius(8.).border(1., Color::Border) + |cx|
                    {
                        for frame in rows {
                            let id = frame.key;
                            let scale = 0.9 + 0.1 * frame.presence;
                            column(cx).key(id).absolute(0., frame.offset).inset_right(0.)
                                .height(frame.extent).clip(true).scale(scale, scale).opacity(frame.presence)
                                .background(Color::Panel) + |cx|
                            {
                                row(cx).height(ROW - 1.).width_percent(100.).padding_x(10).padding_y(8)
                                    .gap(10).align(Align::Center) + |cx|
                                {
                                    column(cx).width(10.).height(10.).radius(5.)
                                        .background(Color::Literal(COLORS[(id % 5) as usize])) + |_cx|
                                    {};
                                    text!(cx, "Item {id}").grow(1.);
                                    if button(cx).text("Remove")
                                        .aria_label(format!("Remove item {id}"))
                                        .disabled(frame.exiting).clicked()
                                    {
                                        removed = Some(id);
                                    }
                                };
                                column(cx).height(1.).shrink(0.).background(Color::Border) + |_cx| {};
                            };
                        }
                    };
                },
            );
        };
        if ids.is_empty() {
            text(cx, "No items: add some.").color(Color::Muted);
        }
    };
    if let Some(id) = removed {
        items.update(|ids| ids.retain(|&item| item != id));
    }
}
