use super::*;
use plico::{VirtualClock, prelude::*};
use plico_renderer::{FrameSource, GesturePhase, WheelDeltaMode, WheelEvent};
use std::{hint::black_box, time::Instant};

struct Document;

impl HostView for Document {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx)
            .width(300.)
            .height(240.)
            .scroll_y(true)
            .copy_selection(|parts, _| {
                let [part] = parts else { return None };
                Some(plico::ClipboardContent {
                    text: Some(format!("{}:{}", part.index, &part.text[part.range.clone()])),
                    ..Default::default()
                })
            })
            + |cx| {
                for row in 0_u64..1000 {
                    text!(cx, "Paragraph {row}").key(row).height(24.).shrink(0.);
                }
            };
    }
}

#[test]
#[ignore = "manual CPU benchmark for copying a short selection near the end of a document"]
fn profile_selection_copy() {
    let mut source = Source::new(Document);
    source.build_frame(&mut TextContext::new(), 340, 280);
    let entity = source.adapter.selection.paragraphs[998].entity;
    source.adapter.selection.anchor = Some(Endpoint { entity, byte: 10 });
    source.adapter.selection.head = Some(Endpoint { entity, byte: 13 });
    let copy = || {
        source
            .adapter
            .copy_selection(&source.engine, SelectionCopyMode::Display)
    };
    let Some(ClipboardRequest::WriteContent(content)) = copy() else {
        panic!("expected formatted clipboard text");
    };
    assert_eq!(content.text.as_deref(), Some("998:998"));
    let mut samples = Vec::new();
    for iteration in 0..2020 {
        let start = Instant::now();
        black_box(copy());
        let elapsed = start.elapsed();
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!(
        "short-rich-copy p50 {:?} p95 {:?}",
        samples[1000], samples[1900]
    );
}

#[test]
#[ignore = "manual CPU benchmark for copying across a nested selection scope"]
fn profile_nested_selection_copy() {
    struct Nested;
    impl HostView for Nested {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).selectable(true)
                + |cx| {
                    text(cx, "first");
                    column(cx).selectable(true)
                        + |cx| {
                            for index in 0_u64..1000 {
                                text!(cx, "Inner {index}").key(index);
                            }
                        };
                    text(cx, "last");
                };
        }
    }
    let mut source = Source::new(Nested);
    source.build_frame(&mut TextContext::new(), 340, 280);
    assert_eq!(source.adapter.selection.paragraphs.len(), 1002);
    let owner = source.adapter.selection.paragraphs[0].group;
    source.adapter.select_all_text(owner);
    assert_eq!(source.selected_text().as_deref(), Some("first\n\nlast"));
    let mut samples = Vec::new();
    for iteration in 0..2020 {
        let start = Instant::now();
        black_box(source.selected_text());
        let elapsed = start.elapsed();
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!(
        "nested-copy p50 {:?} p95 {:?}",
        samples[1000], samples[1900]
    );
    let pointer = Point { x: 12., y: 70. };
    let hit = || {
        source
            .adapter
            .selection_point(&source.engine, black_box(pointer), true)
    };
    let first = source.adapter.selection.paragraphs[0].entity;
    assert_eq!(hit().unwrap().entity, first);
    samples.clear();
    for iteration in 0..2020 {
        let start = Instant::now();
        black_box(hit());
        let elapsed = start.elapsed();
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!(
        "nested-drag p50 {:?} p95 {:?}",
        samples[1000], samples[1900]
    );
}

#[test]
#[ignore = "manual CPU benchmark for a wide scroll container's hit walk"]
fn profile_wide_hit_walk() {
    struct List;
    impl HostView for List {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(300).height(240).scroll_y(true)
                + |cx| {
                    for row in 0_u64..1000 {
                        button(cx)
                            .text("Target")
                            .key(row)
                            .width(100)
                            .height(24)
                            .shrink(0.);
                    }
                };
        }
    }
    let mut source = Source::new(List);
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    let mut render = |s: &mut Source<List>| {
        s.render_frame(&mut scene, &mut tcx, (340, 280), 1.)
            .unwrap();
    };
    render(&mut source);
    let point = Point { x: 25., y: 12. };
    let expected = source.hit_test(point).unwrap();
    let mut first = Vec::new();
    let mut warm = Vec::new();
    for iteration in 0..220 {
        let delta_y = if iteration % 2 == 0 { 1.25 } else { -1.25 };
        assert!(
            source
                .handle_event(UiEvent::Wheel(WheelEvent {
                    position: point,
                    delta_x: 0.,
                    delta_y,
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers: Modifiers::empty(),
                }))
                .handled
        );
        render(&mut source);
        let start = Instant::now();
        let hit = source.hit_test(black_box(point));
        let elapsed = start.elapsed();
        assert_eq!(hit, Some(expected));
        let start = Instant::now();
        let hit = source.hit_test(black_box(point));
        let cached_elapsed = start.elapsed();
        assert_eq!(hit, Some(expected));
        if iteration >= 20 {
            first.push(elapsed);
            warm.push(cached_elapsed);
        }
    }
    first.sort_unstable();
    warm.sort_unstable();
    eprintln!("wide-hit first {:?} warm {:?}", first[100], warm[100]);
}

#[test]
#[ignore = "manual CPU benchmark for hit testing outside a scrollport"]
fn profile_clipped_hit_walk() {
    struct Clipped(bool);
    impl HostView for Clipped {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(320).height(260)
                + |cx| {
                    button(cx)
                        .text("Behind")
                        .width(60)
                        .height(24)
                        .absolute(0., 150.);
                    column(cx)
                        .absolute(0., 0.)
                        .width(200)
                        .height(120)
                        .scroll_y(true)
                        + |cx| {
                            for row in 0_u64..1000 {
                                let node = button(cx)
                                    .text("Row")
                                    .key(row)
                                    .width(60)
                                    .height(24)
                                    .shrink(0.);
                                if self.0 {
                                    node.absolute(0., 150.);
                                }
                            }
                        };
                };
        }
    }

    let point = Point { x: 20., y: 160. };
    for overlap in [false, true] {
        let mut source = Source::new(Clipped(overlap));
        source.build_frame(&mut TextContext::new(), 340, 280);
        let expected = source.hit_test(point).unwrap();
        assert_eq!(source.engine.node(expected).unwrap().text, "Behind");
        let mut samples = Vec::new();
        for iteration in 0..2020 {
            let start = Instant::now();
            let hit = source.hit_test(black_box(point));
            let elapsed = start.elapsed();
            assert_eq!(hit, Some(expected));
            if iteration >= 20 {
                samples.push(elapsed);
            }
        }
        samples.sort_unstable();
        eprintln!(
            "clipped-hit overlap={overlap}: p50 {:?} p95 {:?}",
            samples[1000], samples[1900]
        );
    }
}

#[test]
#[ignore = "manual CPU benchmark for two moves among 1000 hit-test siblings"]
fn profile_wide_hit_updates() {
    struct Wide(bool);
    impl HostView for Wide {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(200).height(240)
                + |cx| {
                    for index in 0_u64..1000 {
                        let y = 24. * index as f32;
                        let shift = match (index, self.0) {
                            (950, true) => 24. - y,
                            (999, true) => -y,
                            _ => 0.,
                        };
                        button(cx)
                            .text("Row")
                            .key(index)
                            .width(60)
                            .height(24)
                            .absolute(0., y)
                            .translate(0., shift)
                            .motion(Motion::None);
                    }
                };
        }
    }
    let mut source = Source::new(Wide(false));
    let mut text = TextContext::new();
    let points = [Point { x: 20., y: 12. }, Point { x: 20., y: 36. }];
    source.build_frame(&mut text, 300, 240);
    let resting = points.map(|point| source.hit_test(point).unwrap());
    let rebuilds = source.frame_diagnostics().hit_test.rebuilds;
    let mut moved = None;
    let mut samples = Vec::new();
    for iteration in 0..220 {
        source.update(|view| view.0 = !view.0);
        source.build_frame(&mut text, 300, 240);
        let start = Instant::now();
        let hit = source.hit_test(black_box(points[0])).unwrap();
        let elapsed = start.elapsed();
        let hits = [hit, source.hit_test(points[1]).unwrap()];
        if source.view().0 {
            assert_ne!(hits[0], resting[0]);
            assert_ne!(hits[1], resting[1]);
            assert_eq!(hits, *moved.get_or_insert(hits));
        } else {
            assert_eq!(hits, resting);
        }
        assert_eq!(source.frame_diagnostics().hit_test.rebuilds, rebuilds);
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!(
        "wide-hit-update p50 {:?} p95 {:?}",
        samples[100], samples[190]
    );
}

#[test]
#[ignore = "manual CPU benchmark for hit bounds after two independent moves"]
fn profile_disjoint_hit_updates() {
    struct Moving(bool);
    impl HostView for Moving {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx).width(320).height(260)
                + |cx| {
                    let shift = if self.0 { 45. } else { 0. };
                    button(cx)
                        .text("First")
                        .width(44)
                        .height(24)
                        .absolute(0., 0.)
                        .translate(shift, 0.)
                        .motion(Motion::None);
                    button(cx)
                        .text("Second")
                        .width(44)
                        .height(24)
                        .absolute(0., 30.)
                        .translate(shift, 0.)
                        .motion(Motion::None);
                    column(cx)
                        .absolute(130., 0.)
                        .width(160)
                        .height(240)
                        .scroll_y(true)
                        + |cx| {
                            for row in 0_u64..1000 {
                                text!(cx, "Static row {row}").key(row).height(24).shrink(0.);
                            }
                        };
                };
        }
    }
    let mut source = Source::new(Moving(false));
    let mut tcx = TextContext::new();
    let mut scene = Scene::new();
    let mut render = |s: &mut Source<Moving>| {
        s.render_frame(&mut scene, &mut tcx, (340, 280), 1.)
            .unwrap();
    };
    render(&mut source);
    let first = source.hit_test(Point { x: 20., y: 12. }).unwrap();
    let second = source.hit_test(Point { x: 20., y: 42. }).unwrap();
    assert!(source.placed_nodes().len() >= 1000);
    let mut samples = Vec::new();
    for iteration in 0..220 {
        source.update(|view| view.0 = !view.0);
        render(&mut source);
        let (x, old) = if source.view().0 {
            (65., 20.)
        } else {
            (20., 65.)
        };
        let start = Instant::now();
        let found = source.hit_test(Point { x, y: 12. });
        let elapsed = start.elapsed();
        assert_eq!(found, Some(first));
        assert_eq!(source.hit_test(Point { x, y: 42. }), Some(second));
        assert!(source.hit_test(Point { x: old, y: 12. }).is_none());
        if iteration >= 20 {
            samples.push(elapsed);
        }
    }
    samples.sort_unstable();
    eprintln!("disjoint-hit p50 {:?} p95 {:?}", samples[100], samples[190]);
}

#[test]
#[ignore = "manual CPU benchmark for editing one paragraph in a selectable document"]
fn profile_selectable_paragraph_edit() {
    struct Editable(bool);
    impl HostView for Editable {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(300)
                .height(240)
                .scroll_y(true)
                .selectable(true)
                + |cx| {
                    text(
                        cx,
                        if self.0 {
                            "Updated title"
                        } else {
                            "Original title"
                        },
                    )
                    .height(24)
                    .shrink(0.);
                    for row in 1_u64..1000 {
                        text!(cx, "Unchanged paragraph {row}")
                            .key(row)
                            .height(24)
                            .shrink(0.);
                    }
                };
        }
    }
    let mut source = Source::new(Editable(false));
    let mut scene = Scene::new();
    let mut tcx = TextContext::new();
    let mut frame = |s: &mut Source<Editable>| {
        s.render_frame(&mut scene, &mut tcx, (340, 280), 1.)
            .unwrap();
    };
    frame(&mut source);
    assert_eq!(source.adapter.selection.paragraphs.len(), 1000);
    let point = Point { x: 20., y: 12. };
    black_box(source.hit_test(point));
    let mut samples = Vec::new();
    let mut backend = Vec::new();
    let mut visited = Vec::new();
    let mut hits = Vec::new();
    for iteration in 0..120 {
        source.update(|view| view.0 = !view.0);
        let start = Instant::now();
        frame(&mut source);
        let elapsed = start.elapsed();
        let hit_start = Instant::now();
        black_box(source.hit_test(point));
        let hit_elapsed = hit_start.elapsed();
        let stats = source.frame_diagnostics().backend;
        assert!(stats.selection_visits > 0);
        if iteration >= 20 {
            samples.push(elapsed);
            backend.push(stats.layout_micros);
            visited.push(stats.selection_visits);
            hits.push(hit_elapsed);
        }
    }
    samples.sort_unstable();
    backend.sort_unstable();
    visited.sort_unstable();
    hits.sort_unstable();
    eprintln!(
        "paragraph-edit p50 {:?} p95 {:?} backend {}us visited {} first-hit {:?}",
        samples[50], samples[95], backend[50], visited[50], hits[50]
    );
}

#[test]
#[ignore = "manual CPU benchmark for a range growing during edge scrolling"]
fn profile_text_selection_edge_scroll() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(Document, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut render = |source: &mut Source<Document>| {
        source
            .render_frame(&mut scene, &mut text, (340, 280), 1.)
            .unwrap();
    };
    render(&mut source);
    let pointer = |phase, position| {
        UiEvent::Pointer(plico_renderer::PointerEvent {
            phase,
            position,
            button: (phase == PointerPhase::Down).then_some(plico_renderer::PointerButton::Primary),
            buttons: 1,
            modifiers: plico::Modifiers::empty(),
            properties: Default::default(),
        })
    };
    assert!(
        source
            .handle_event(pointer(PointerPhase::Down, Point { x: 30., y: 40. }))
            .handled
    );
    assert!(
        source
            .handle_event(pointer(PointerPhase::Move, Point { x: 50., y: 260. }))
            .handled
    );
    render(&mut source);
    let declarations = source.batch_stats().declaration_passes;
    let mut samples = Vec::new();
    for frame in 0..220 {
        clock.advance(Duration::from_millis(8)).unwrap();
        let start = Instant::now();
        let response = source.handle_event(pointer(
            PointerPhase::Move,
            Point {
                x: 50. + f64::from(frame % 2),
                y: 260.,
            },
        ));
        render(&mut source);
        let elapsed = start.elapsed();
        assert!(response.handled);
        assert!(source.frame_diagnostics().backend.flatten_visits > 0);
        assert_eq!(source.frame_diagnostics().backend.layout_runs, 0);
        if frame >= 20 {
            samples.push(elapsed);
        }
    }
    assert_eq!(source.batch_stats().declaration_passes, declarations);
    assert!(source.selected_text().unwrap().split("\n\n").count() > 60);
    samples.sort_unstable();
    eprintln!(
        "edge-drag-frame p50 {:?} p95 {:?}",
        samples[100], samples[190]
    );
}

#[test]
#[ignore = "manual CPU benchmark for selection pointer hit testing"]
fn profile_selection_point() {
    let mut source = Source::new(Document);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 340, 280);
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 12_000.25,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .handled
    );
    source.build_frame(&mut text, 340, 280);
    assert_eq!(source.adapter.selection.paragraphs.len(), 1000);
    source.adapter.selection.anchor = Some(Endpoint {
        entity: source.adapter.selection.paragraphs[500].entity,
        byte: 0,
    });
    let cases = [
        ("inside", false, Point { x: 45., y: 115. }, Some(504)),
        ("drag-inside", true, Point { x: 45., y: 115. }, Some(504)),
        ("drag-above", true, Point { x: 45., y: -12. }, Some(500)),
        ("drag-below", true, Point { x: 45., y: 260. }, Some(510)),
        ("outside", false, Point { x: 320., y: 115. }, None),
    ];
    for (label, dragging, point, row) in cases {
        let expected = source
            .adapter
            .selection_point(&source.engine, point, dragging);
        assert_eq!(
            expected.map(|end| end.entity),
            row.map(|index| source.adapter.selection.paragraphs[index].entity),
            "{label}"
        );
        let mut samples = Vec::new();
        for iteration in 0..512 {
            let start = Instant::now();
            let found = source.adapter.selection_point(
                &source.engine,
                black_box(point),
                black_box(dragging),
            );
            let elapsed = start.elapsed();
            assert!(found == expected);
            if iteration >= 12 {
                samples.push(elapsed);
            }
        }
        samples.sort_unstable();
        eprintln!("{label} p50 {:?} p95 {:?}", samples[250], samples[475]);
    }
}
