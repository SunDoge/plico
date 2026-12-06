use super::*;
use crate::{HostView, Source};
use plico::prelude::*;
use plico_renderer::{FrameSource, TextContext};

struct Ports(usize);

impl HostView for Ports {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(240).height(200).scroll_y(true) + |cx| {
            for row in 0..self.0 {
                column(cx).key(row).height(36).width(135).shrink(0.).scroll_y(true) + |cx| {
                    column(cx).height(94).width(110).shrink(0.) + |_| {};
                };
            }
        };
    }
}

fn ports(count: usize) -> Source<Ports> {
    let mut source = Source::new(Ports(count));
    source.build_frame(&mut TextContext::new(), 260, 220);
    assert!(source.adapter.scrollbars.states.len() >= count);
    source
}

fn flat_changed(adapter: &Adapter, engine: &Engine) -> bool {
    adapter.scrollbars.states.iter().any(|(id, state)| {
        adapter.placed_indices.get(id).is_some_and(|&index| {
            (state.inside, state.pinned) != adapter.scrollbar_pointer(engine, index)
        })
    })
}

#[test]
fn indexed_pointer_reveals_overlapping_ports_and_clears_them_on_leave() {
    let mut source = ports(40);
    let engine = &source.engine;
    let adapter = &mut source.adapter;
    for pointer in [
        Some((12., 10.)),
        Some((132., 10.)),
        Some((12., 44.)),
        Some((200., 44.)),
        None,
    ] {
        adapter.scrollbars.pointer = pointer;
        let expected = flat_changed(adapter, engine);
        assert_eq!(adapter.scrollbar_pointer_changed(engine), expected);
        adapter.update_scrollbars(engine);
        for (&id, state) in &adapter.scrollbars.states {
            let index = adapter.placed_indices[&id];
            assert_eq!(
                (state.inside, state.pinned),
                adapter.scrollbar_pointer(engine, index)
            );
        }
        if pointer == Some((12., 10.)) {
            assert_eq!(adapter.scrollbars.active_pointer.len(), 2);
        }
    }
    assert!(adapter.scrollbars.active_pointer.is_empty());

    let id = adapter.placed[adapter.scroll_indices[1]].node_id;
    adapter.scrollbar_drag = Some((id, ScrollAxis::Vertical, 0., 0.));
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.update_scrollbars(engine);
    assert!(!adapter.scrollbars.states[&id].inside);
    assert!(adapter.scrollbars.states[&id].pinned);
    assert_eq!(
        adapter.placed[adapter.placed_indices[&id]]
            .scroll
            .interaction,
        2
    );
    adapter.scrollbar_drag = None;
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.update_scrollbars(engine);
    assert!(adapter.scrollbars.active_pointer.is_empty());
}

#[test]
#[ignore = "manual CPU benchmark for scrollbar pointer changes with many nested ports"]
fn profile_scrollbar_pointer_changes() {
    use std::{hint::black_box, time::Instant};

    let mut source = ports(2_048);
    let engine = &source.engine;
    let adapter = &mut source.adapter;
    adapter.scrollbars.pointer = Some((12., 10.));
    adapter.update_scrollbars(engine);
    let mut times = [Vec::with_capacity(200), Vec::with_capacity(200)];
    for step in 0..220 {
        adapter.scrollbars.pointer = Some((12. + (step % 67) as f64, 9. + (step % 9) as f64));
        for path in [step % 2, 1 - step % 2] {
            let start = Instant::now();
            let changed = if path == 0 {
                flat_changed(adapter, engine)
            } else {
                adapter.scrollbar_pointer_changed(engine)
            };
            let elapsed = start.elapsed();
            assert!(!black_box(changed));
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
    }
    for (label, samples) in ["flat", "indexed"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[100], samples[190]);
    }
}

#[test]
fn timer_frames_sample_only_the_scrollbar_that_is_fading() {
    use plico::VirtualClock;
    use plico_renderer::Scene;

    let clock = VirtualClock::default();
    let mut source = Source::with_clock(Ports(40), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (260, 220), 1.)
        .unwrap();
    let index = source.adapter.scroll_indices[1];
    let id = source.adapter.placed[index].node_id;
    source.adapter.scrollbars.reveal(id, Duration::ZERO);
    source
        .render_frame(&mut scene, &mut text, (260, 220), 1.)
        .unwrap();
    assert_eq!(source.adapter.placed[index].scroll.opacity, 1.);

    for (time, opacity) in [(900, 0.5), (1000, 0.)] {
        clock.set(Duration::from_millis(time)).unwrap();
        source
            .render_frame(&mut scene, &mut text, (260, 220), 1.)
            .unwrap();
        assert_eq!(source.adapter.stats.scroll_visits, 1);
        assert_eq!(source.adapter.stats.layout_runs, 0);
        assert!((source.adapter.placed[index].scroll.opacity - opacity).abs() < 1e-5);
    }
    assert!(!source.has_anim());
}

#[test]
#[ignore = "manual CPU benchmark for sparse scrollbar fade sampling"]
fn profile_scrollbar_fade_sampling() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [ports(2_048), ports(2_048)];
    let ids = sources
        .each_ref()
        .map(|source| source.adapter.placed[source.adapter.scroll_indices[1]].node_id);
    for (source, id) in sources.iter_mut().zip(ids) {
        source.engine.set_time(plico::FrameTime::default());
        source.adapter.scrollbars.reveal(id, Duration::ZERO);
        source.adapter.update_scrollbars(&source.engine);
    }
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        let now = Duration::from_micros(800_500 + step as u64 * 800);
        let mut actual = [0.; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            source.engine.set_time(plico::FrameTime {
                now,
                ..Default::default()
            });
            let start = Instant::now();
            if path == 0 {
                source.adapter.update_scrollbars(&source.engine);
            } else {
                source
                    .adapter
                    .update_scrollbar_frame(&source.engine, false, &[]);
            }
            actual[path] = black_box(
                source.adapter.placed[source.adapter.placed_indices[&ids[path]]]
                    .scroll
                    .opacity,
            );
            if step >= 20 {
                times[path].push(start.elapsed());
            }
        }
        assert_eq!(actual[0], actual[1]);
    }
    for (label, samples) in ["all ports", "due only"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}

#[test]
fn local_scroll_updates_its_bar_and_advances_a_sibling_fade() {
    use plico::VirtualClock;
    use plico_renderer::{GesturePhase, Scene, WheelDeltaMode, WheelEvent};

    let clock = VirtualClock::default();
    let mut sources = [
        Source::with_clock(Ports(40), clock.clone()),
        Source::with_clock(Ports(40), clock.clone()),
    ];
    let mut text = TextContext::new();
    let mut scenes = [Scene::new(), Scene::new()];
    let render = |source: &mut Source<Ports>, scene: &mut Scene, text: &mut TextContext| {
        source.render_frame(scene, text, (260, 220), 1.).unwrap();
    };
    for (source, scene) in sources.iter_mut().zip(&mut scenes) {
        render(source, scene, &mut text);
        let sibling = source.adapter.placed[source.adapter.scroll_indices[2]].node_id;
        source.adapter.scrollbars.reveal(sibling, Duration::ZERO);
        render(source, scene, &mut text);
    }
    for time in [200, 900] {
        clock.set(Duration::from_millis(time)).unwrap();
        for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
            assert!(
                source
                    .handle_event(UiEvent::Wheel(WheelEvent {
                        position: Point { x: 12., y: 10. },
                        delta_x: 0.,
                        delta_y: 12.,
                        delta_mode: WheelDeltaMode::Pixel,
                        phase: GesturePhase::Changed,
                        modifiers: Default::default(),
                    }))
                    .handled
            );
            source.adapter.scrollbars.dirty |= path == 0;
            render(source, scene, &mut text);
        }
        let [full, local] = &sources;
        for (expected, actual) in full.adapter.placed.iter().zip(&local.adapter.placed) {
            assert_eq!(actual.scroll, expected.scroll);
        }
    }
    let [full, local] = &sources;
    assert_eq!(full.adapter.stats.scroll_visits, 41);
    assert_eq!(local.adapter.stats.scroll_visits, 2);
    assert!(local.adapter.stats.flatten_visits < 10);
    let scroll = |port: usize| local.adapter.placed[local.adapter.scroll_indices[port]].scroll;
    assert_eq!(scroll(1).offset, [0., 24.]);
    assert_eq!(scroll(1).opacity, 1.);
    assert!((scroll(2).opacity - 0.5).abs() < 1e-5);
}

#[test]
#[ignore = "manual CPU benchmark for sampling scrollbars during a local scroll"]
fn profile_scrollbar_local_projection() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [ports(2_048), ports(2_048)];
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for source in &mut sources {
        source.adapter.scrollbars.pointer = Some((12., 10.));
        source.adapter.update_scrollbars(&source.engine);
    }
    for step in 0..180 {
        let mut actual = [0.; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let index = source.adapter.scroll_indices[1];
            let id = source.adapter.placed[index].node_id;
            let now = Duration::from_millis(step as u64 * 16);
            source.engine.set_time(plico::FrameTime {
                now,
                ..Default::default()
            });
            source.adapter.placed[index].scroll.offset[1] = if step % 2 == 0 { 12. } else { 24. };
            source.adapter.scrollbars.reveal(id, now);
            let patch = index..index + 2;
            let start = Instant::now();
            source.adapter.update_scrollbar_frame(
                &source.engine,
                true,
                if path == 1 {
                    std::slice::from_ref(&patch)
                } else {
                    &[]
                },
            );
            actual[path] = black_box(source.adapter.placed[index].scroll.opacity);
            if step >= 20 {
                times[path].push(start.elapsed());
            }
        }
        assert_eq!(actual, [1.; 2]);
    }
    for (label, samples) in ["all ports", "local"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}

#[test]
fn pointer_frames_sample_only_changed_ports() {
    use plico::VirtualClock;
    use plico_renderer::{PointerEvent, Scene};

    let clock = VirtualClock::default();
    let mut sources = [
        Source::with_clock(Ports(40), clock.clone()),
        Source::with_clock(Ports(40), clock.clone()),
    ];
    let mut scenes = [Scene::new(), Scene::new()];
    let mut text = TextContext::new();
    for (source, scene) in sources.iter_mut().zip(&mut scenes) {
        source
            .render_frame(scene, &mut text, (260, 220), 1.)
            .unwrap();
    }
    for (phase, x, y, visits) in [
        (PointerPhase::Move, 12., 10., 2),
        (PointerPhase::Move, 12., 44., 2),
        (PointerPhase::Move, 200., 44., 1),
        (PointerPhase::Leave, 200., 44., 1),
    ] {
        clock.advance(Duration::from_millis(16)).unwrap();
        for (path, (source, scene)) in sources.iter_mut().zip(&mut scenes).enumerate() {
            let response = source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position: Point { x, y },
                button: None,
                buttons: 0,
                modifiers: Default::default(),
                properties: Default::default(),
            }));
            assert!(response.request_redraw);
            source.adapter.scrollbars.dirty |= path == 0;
            source
                .render_frame(scene, &mut text, (260, 220), 1.)
                .unwrap();
        }
        let [full, local] = &sources;
        assert_eq!(full.adapter.stats.scroll_visits, 41);
        assert_eq!(local.adapter.stats.scroll_visits, visits);
        assert_eq!(local.adapter.stats.layout_runs, 0);
        for (expected, actual) in full.adapter.placed.iter().zip(&local.adapter.placed) {
            assert_eq!(actual.scroll, expected.scroll);
        }
    }
}

#[test]
fn pointer_updates_coalesce_and_release_a_drag_over_the_same_track() {
    let mut source = ports(40);
    let engine = &source.engine;
    let adapter = &mut source.adapter;
    adapter.scrollbars.pointer = Some((12., 10.));
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.scrollbars.pointer = None;
    assert!(!adapter.scrollbar_pointer_changed(engine));
    assert!(adapter.scrollbars.pointer_changes.is_empty());

    let index = adapter.scroll_indices[1];
    let node = &adapter.placed[index];
    let id = node.node_id;
    let track = scrollbar::track(node, ScrollAxis::Vertical)
        .unwrap()
        .center();
    adapter.scrollbars.pointer = Some((track.x, track.y));
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.update_scrollbar_frame(engine, false, &[]);
    assert_eq!(adapter.placed[index].scroll.interaction, 1);

    adapter.scrollbar_drag = Some((id, ScrollAxis::Vertical, 0., 0.));
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.update_scrollbar_frame(engine, false, &[]);
    assert_eq!(adapter.placed[index].scroll.interaction, 2);

    adapter.scrollbar_drag = None;
    assert!(adapter.scrollbar_pointer_changed(engine));
    adapter.update_scrollbar_frame(engine, false, &[]);
    assert_eq!(adapter.placed[index].scroll.interaction, 1);
}

#[test]
#[ignore = "manual CPU benchmark for sampling after a scrollbar pointer transition"]
fn profile_scrollbar_pointer_sampling() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [ports(2_048), ports(2_048)];
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for source in &mut sources {
        source.adapter.scrollbars.pointer = Some((12., 10.));
        source.adapter.update_scrollbars(&source.engine);
    }
    for step in 0..180 {
        let mut actual = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let adapter = &mut source.adapter;
            adapter.scrollbars.pointer = Some((12., if step % 2 == 0 { 44. } else { 10. }));
            source.engine.set_time(plico::FrameTime {
                now: Duration::from_millis(step as u64 * 16),
                ..Default::default()
            });
            assert!(adapter.scrollbar_pointer_changed(&source.engine));
            let start = Instant::now();
            if path == 0 {
                adapter.update_scrollbars(&source.engine);
            } else {
                adapter.update_scrollbar_frame(&source.engine, false, &[]);
            }
            let elapsed = start.elapsed();
            let first = adapter.scroll_indices[1];
            let second = adapter.scroll_indices[2];
            actual[path] = Some(black_box([first, second].map(|i| adapter.placed[i].scroll)));
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(actual[0], actual[1]);
    }
    for (label, samples) in ["all ports", "changed pointer ports"]
        .into_iter()
        .zip(&mut times)
    {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}
