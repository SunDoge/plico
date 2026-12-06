use super::*;
use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::FrameSource;

const ANCHOR: u64 = 10;

struct View {
    siblings: usize,
    duplicates: bool,
    reverse: bool,
    retarget: bool,
}

impl HostView for View {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        for i in 0..self.siblings {
            column(cx).key(i).height(2.).end();
        }
        let order = if self.reverse { [1_usize, 0] } else { [0, 1] };
        for id in order {
            if id == 1 && !self.duplicates {
                continue;
            }
            cx.element(
                (self.siblings + id).into(),
                Kind::Column,
                plico::Style {
                    height: Some(12.),
                    anchor_id: Some(if self.retarget && id == 0 { 20 } else { ANCHOR }),
                    ..Default::default()
                },
                "",
                |_| {},
            );
        }
    }
}

fn build(siblings: usize, duplicates: bool) -> (Source<View>, TextContext) {
    let mut source = Source::new(View {
        siblings,
        duplicates,
        reverse: false,
        retarget: false,
    });
    let mut text = TextContext::new();
    let height = (siblings as u32 * 2 + 64).max(240);
    source.build_frame(&mut text, 320, height);
    (source, text)
}

fn scan(adapter: &Adapter, engine: &Engine, token: u64) -> Option<(NodeId, [f32; 4])> {
    let found = adapter.placed.iter().map(|p| p.node_id).find(|node| {
        adapter
            .reverse
            .get(node)
            .and_then(|&entity| engine.node(entity))
            .is_some_and(|node| node.style.anchor_id == Some(token))
    })?;
    adapter.visual_bounds(found).map(|bounds| (found, bounds))
}

#[test]
fn indexed_placement_matches_paint_order_after_reorder_retarget_and_removal() {
    let (mut source, mut text) = build(24, true);
    let token = ANCHOR;
    let found = |source: &Source<View>| {
        let expected = scan(&source.adapter, &source.engine, token);
        assert_eq!(
            source.adapter.popup_anchor_bounds(&source.engine, token),
            expected
        );
        expected.map(|(id, _)| id)
    };
    let first = found(&source).unwrap();
    assert_eq!(source.engine.popup_anchor_candidates(token).len(), 2);
    source.update(|view| view.reverse = true);
    source.build_frame(&mut text, 320, 240);
    let second = found(&source).unwrap();
    assert_ne!(first, second);
    source.update(|view| view.retarget = true);
    source.build_frame(&mut text, 320, 240);
    assert_eq!(found(&source), Some(second));
    assert_eq!(source.engine.popup_anchor_candidates(token).len(), 1);
    source.update(|view| view.duplicates = false);
    source.build_frame(&mut text, 320, 240);
    assert_eq!(found(&source), None);
    assert!(source.engine.popup_anchor_candidates(token).is_empty());
}

#[test]
#[ignore = "manual CPU benchmark for visible popup anchor lookup"]
fn profile_popup_anchor_lookup() {
    use std::{hint::black_box, time::Instant};
    for count in [128, 2048] {
        let (source, _) = build(count, false);
        let (adapter, engine, token) = (&source.adapter, &source.engine, ANCHOR);
        assert!(adapter.placed.len() > count);
        let expected = scan(adapter, engine, token).unwrap();
        let mut times = [Vec::with_capacity(400), Vec::with_capacity(400)];
        for step in 0..440 {
            for path in [step % 2, 1 - step % 2] {
                let start = Instant::now();
                let found = black_box(if path == 0 {
                    scan(adapter, engine, token)
                } else {
                    adapter.popup_anchor_bounds(engine, token)
                });
                if step >= 40 {
                    times[path].push(start.elapsed());
                }
                assert_eq!(found, Some(expected));
            }
        }
        for (label, samples) in ["scan", "indexed"].into_iter().zip(&mut times) {
            samples.sort_unstable();
            eprintln!(
                "{count} nodes {label}: p50 {:?}, p95 {:?}",
                samples[200], samples[380]
            );
        }
    }
}

#[test]
#[ignore = "manual CPU benchmark for top-level popup candidate discovery"]
fn profile_popup_root_discovery() {
    use std::{hint::black_box, time::Instant};

    for count in [128_usize, 2048] {
        let mut engine = Engine::default();
        engine
            .frame_declarations(|cx| {
                for i in 0..count {
                    cx.element(i.into(), Kind::Column, plico::Style::default(), "", |_| {});
                }
                cx.element(
                    "popup".into(),
                    Kind::Column,
                    plico::Style {
                        popup_anchor: Some(ANCHOR),
                        ..Default::default()
                    },
                    "",
                    |_| {},
                );
            })
            .unwrap();
        let expected = engine.find(engine.root(), "popup").unwrap();
        let mut times = [Vec::with_capacity(400), Vec::with_capacity(400)];
        for step in 0..440 {
            for path in [step % 2, 1 - step % 2] {
                let start = Instant::now();
                let roots: Vec<_> = if path == 0 {
                    engine
                        .node(engine.root())
                        .unwrap()
                        .children
                        .iter()
                        .copied()
                        .filter(|&entity| {
                            engine
                                .node(entity)
                                .is_some_and(|node| node.style.popup_anchor.is_some())
                        })
                        .collect()
                } else {
                    anchored_popup_roots(&engine).collect()
                };
                if step >= 40 {
                    times[path].push(start.elapsed());
                }
                assert_eq!(black_box(roots), [expected]);
            }
        }
        for (label, samples) in ["scan", "retained"].into_iter().zip(&mut times) {
            samples.sort_unstable();
            eprintln!(
                "{count} root siblings {label}: p50 {:?}, p95 {:?}",
                samples[200], samples[380]
            );
        }
    }
}
