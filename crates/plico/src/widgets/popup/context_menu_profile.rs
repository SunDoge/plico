use super::{ContextMenuState, context_menu_base};
use crate::{Engine, UiContext, widgets::row};
use std::{hint::black_box, time::Instant};

#[test]
fn secondary_click_opens_only_its_menu_and_removing_the_anchor_closes_it() {
    fn draw(
        engine: &mut Engine,
        states: &mut [ContextMenuState; 2],
        built: &mut [usize; 2],
        second_anchor: bool,
    ) {
        engine
            .frame_declarations(|cx| {
                for (index, state) in states.iter_mut().enumerate() {
                    let anchor = cx.popover_anchor(index);
                    if index == 0 || second_anchor {
                        row(cx).key(index).context_menu_anchor(anchor).end();
                    }
                    context_menu_base(cx, anchor, state, "Menu").children(|_| built[index] += 1);
                }
            })
            .unwrap();
    }

    let mut engine = Engine::default();
    let mut states = [ContextMenuState::default(), ContextMenuState::default()];
    let mut built = [0; 2];
    draw(&mut engine, &mut states, &mut built, true);
    assert_eq!(built, [0, 0]);

    let second = engine.node(engine.root()).unwrap().children[1];
    engine.queue_secondary_click(second);
    draw(&mut engine, &mut states, &mut built, true);
    assert_eq!(built, [0, 1]);
    assert!(states[1].is_open());

    draw(&mut engine, &mut states, &mut built, false);
    assert!(!states[1].is_open());
    assert_eq!(built[0], 0);
}

#[test]
#[ignore = "release benchmark"]
fn profile_closed_context_menus() {
    const WARMUP: usize = 12;
    const SAMPLES: usize = 80;

    fn show(cx: &mut UiContext<'_>, states: &mut [ContextMenuState]) {
        for (index, state) in states.iter_mut().enumerate() {
            let anchor = cx.popover_anchor(index);
            row(cx).key(index).context_menu_anchor(anchor).end();
            context_menu_base(cx, anchor, state, "Menu").children(|_| {
                panic!("closed context menu should not build its items");
            });
        }
    }

    for rows in [128, 1024, 4096] {
        let mut engine = Engine::default();
        let mut states = vec![ContextMenuState::default(); rows];
        let mut durations = Vec::with_capacity(SAMPLES);
        for index in 0..(WARMUP + SAMPLES) {
            let start = Instant::now();
            let stats = engine
                .frame_declarations(|cx| show(cx, &mut states))
                .unwrap();
            let elapsed = start.elapsed();
            assert_eq!(stats.visited, rows);
            if index >= WARMUP {
                durations.push(black_box(elapsed));
            }
        }
        durations.sort_unstable();
        eprintln!(
            "{rows} closed context menus: p50 {:?}, p95 {:?}",
            durations[SAMPLES / 2],
            durations[SAMPLES * 95 / 100]
        );
    }
}
