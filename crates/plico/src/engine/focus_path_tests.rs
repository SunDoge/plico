use super::*;
use crate::widgets::column;

fn nesting(cx: &mut UiContext, depth: usize) -> Entity {
    if depth == 0 {
        return cx.layout_entity();
    }
    column(cx)
        .key("inner")
        .children(|cx| nesting(cx, depth - 1))
        .inner
}

fn rows(
    engine: &mut Engine,
    keys: impl IntoIterator<Item = usize>,
    depth: usize,
) -> Vec<(Identity, Entity)> {
    let mut rows = Vec::new();
    engine
        .frame_declarations(|cx| {
            for key in keys {
                rows.push(
                    column(cx)
                        .key(key)
                        .children(|cx| {
                            let parent = cx.layout_entity();
                            let focused = nesting(cx, depth);
                            (cx.engine.nodes.get(parent).unwrap().identity, focused)
                        })
                        .inner,
                );
            }
        })
        .unwrap();
    rows
}

#[test]
fn focus_path_tracks_reorder_keyboard_visibility_and_unmount() {
    let mut engine = Engine::default();
    let first = rows(&mut engine, [1, 2], 5);
    let [(a, a_child), (b, b_child)] = first[..] else {
        unreachable!()
    };
    let a_inner = engine.nodes.get(a_child).unwrap().identity;
    let b_inner = engine.nodes.get(b_child).unwrap().identity;
    engine.set_focus_state(Some(a_child), true);
    assert!(engine.visible_focus_within(a));
    assert!(engine.focus_within(a_inner));
    assert!(!engine.focus_within(b_inner));
    assert!(!engine.focus_within(b));

    assert_eq!(rows(&mut engine, [2, 1], 5), [first[1], first[0]]);
    engine.set_focus_state(Some(a_child), false);
    assert!(engine.focus_within(a));
    assert!(!engine.visible_focus_within(a));

    engine.set_focus_state(Some(b_child), true);
    assert!(!engine.focus_within(a));
    assert!(engine.visible_focus_within(b));
    rows(&mut engine, [1], 5);
    assert!(!engine.focus_within(b));
    let remounted = rows(&mut engine, [1, 2], 5);
    assert_eq!(remounted[1].0, b);
    assert_ne!(remounted[1].1, b_child);
    assert!(!engine.focus_within(b));
    engine.set_focus_state(Some(remounted[1].1), true);
    assert!(engine.visible_focus_within(b));
    engine.set_focus_state(None, false);
    assert!(!engine.focus_within(b));
}

fn walk_focus_path(engine: &Engine, identity: Identity) -> bool {
    let mut current = engine.focused;
    while let Some(entity) = current {
        let Some(node) = engine.nodes.get(entity) else {
            return false;
        };
        if node.identity == identity {
            return true;
        }
        if entity == engine.root {
            break;
        }
        current = Some(node.identity.parent);
    }
    false
}

#[test]
#[ignore = "manual CPU benchmark for scoped focus queries"]
fn profile_focus_path() {
    use std::{hint::black_box, time::Instant};

    for (count, depth) in [(8, 2), (128, 4), (2048, 12)] {
        let mut engine = Engine::default();
        let rows = rows(&mut engine, 0..count, depth);
        let mut times = [Vec::with_capacity(400), Vec::with_capacity(400)];
        for step in 0..440 {
            let focused_row = step / 10 % count;
            engine.set_focus_state(Some(rows[focused_row].1), true);
            let mut matched = [0; 2];
            for path in [step % 2, 1 - step % 2] {
                let start = Instant::now();
                for &(identity, _) in &rows {
                    let identity = black_box(identity);
                    matched[path] += usize::from(if path == 0 {
                        walk_focus_path(&engine, identity)
                    } else {
                        engine.focus_within(identity)
                    });
                }
                if step >= 40 {
                    times[path].push(start.elapsed());
                }
            }
            assert_eq!(black_box(matched), [1, 1]);
        }
        for (label, samples) in ["walk", "cached"].into_iter().zip(&mut times) {
            samples.sort_unstable();
            eprintln!(
                "{count} rows depth {depth} {label}: p50 {:?}, p95 {:?}",
                samples[200], samples[380]
            );
        }
    }
}
