use super::*;
use crate::{HostView, Source};
use plico::{InputEdit, TextBuffer, VirtualClock, prelude::*};
use plico_renderer::{
    FrameSource, GesturePhase, PaintCommand, Point, Scene, WheelDeltaMode, WheelEvent,
};

struct SplitInputs {
    moving: TextBuffer,
    stationary: Vec<TextBuffer>,
}

impl SplitInputs {
    fn new(count: usize) -> Self {
        Self {
            moving: TextBuffer::new(),
            stationary: (0..count).map(|_| TextBuffer::new()).collect(),
        }
    }
}

impl HostView for SplitInputs {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        row(cx).width(540.).height(180.).gap(24.) + |cx| {
            column(cx).width(220.).height(180.).scroll_y(true) + |cx| {
                text_input(cx, "Moving input", &self.moving).width(150.).height(38.);
                column(cx).height(600.).shrink(0.) + |_| {};
            };
            column(cx).width(220.).height(180.) + |cx| {
                for (key, buffer) in self.stationary.iter().enumerate() {
                    cx.keyed(key, |cx| {
                        text_input(cx, "Stationary input", buffer).width(150.).height(36.).shrink(0.)
                            .placeholder("Ready");
                    });
                }
            };
        };
    }
}

fn stationary_first(source: &Source<SplitInputs>) -> &PlacedNode {
    source
        .adapter
        .input_align_indices
        .iter()
        .map(|&index| &source.adapter.placed[index])
        .filter(|node| node.rect[0] > 220.)
        .min_by(|a, b| a.rect[1].total_cmp(&b.rect[1]))
        .unwrap()
}

fn scene_has_fragment(scene: &Scene, fragment: &Scene) -> bool {
    scene.shares_commands_with(fragment)
        || scene.commands.iter().any(|command| match command {
            PaintCommand::Fragment { scene, .. } => scene_has_fragment(scene, fragment),
            _ => false,
        })
}

fn scroll_left(source: &mut Source<SplitInputs>) {
    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 180., y: 80. },
                delta_x: 0.,
                delta_y: 12.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Default::default(),
            }))
            .handled
    );
}

#[test]
fn local_scroll_reuses_stationary_inputs_and_repaints_a_revised_buffer() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(SplitInputs::new(64), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let render = |source: &mut Source<SplitInputs>, scene: &mut Scene, text: &mut TextContext| {
        source.render_frame(scene, text, (560, 240), 1.).unwrap();
    };
    render(&mut source, &mut scene, &mut text);
    let initial = stationary_first(&source).paint.widget.clone().unwrap();
    let origin = stationary_first(&source).content_origin;
    assert!(scene_has_fragment(&scene, &initial));

    for edited in [false, true] {
        if edited {
            source.view().stationary[0].edit(InputEdit::Insert("Updated".to_owned().into()));
        }
        clock.advance(Duration::from_millis(16)).unwrap();
        scroll_left(&mut source);
        render(&mut source, &mut scene, &mut text);
        let stats = &source.adapter.stats;
        assert_eq!(stats.layout_runs, 0);
        assert!(stats.flatten_visits > 0 && stats.flatten_visits < 10);
        assert_eq!(stats.input_align_checks, 1 + usize::from(edited));
        assert_eq!(stats.input_rebuilds, usize::from(edited));
        let outside = stationary_first(&source);
        assert_eq!(outside.content_origin, origin);
        let fragment = outside.paint.widget.as_ref().unwrap();
        assert_eq!(Arc::ptr_eq(fragment, &initial), !edited);
        assert!(scene_has_fragment(&scene, fragment));
        assert_eq!(scene_has_fragment(&scene, &initial), !edited);
    }
}

#[test]
#[ignore = "manual CPU benchmark for checking stationary text inputs during a local scroll"]
fn profile_local_scroll_input_alignment() {
    use std::{hint::black_box, time::Instant};

    let mut source = Source::new(SplitInputs::new(2_048));
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (560, 240), 1.)
        .unwrap();
    scroll_left(&mut source);
    source
        .render_frame(&mut scene, &mut text, (560, 240), 1.)
        .unwrap();
    let adapter = &mut source.adapter;
    assert!(!adapter.placed_indices_changed);
    let index = adapter
        .input_align_indices
        .iter()
        .copied()
        .find(|&index| adapter.placed[index].rect[0] < 220.)
        .unwrap();
    let patch = index..index + 1;
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        for path in [step % 2, 1 - step % 2] {
            adapter.stats.input_align_checks = 0;
            let start = Instant::now();
            if path == 0 {
                let epoch = text.cache_generation();
                for slot in 0..adapter.input_align_indices.len() {
                    let index = adapter.input_align_indices[slot];
                    if !patch.contains(&index)
                        || !adapter.reuse_scroll_input(index, epoch, &source.engine, true)
                    {
                        adapter.align_input(index, &mut text, &source.engine);
                    }
                }
            } else {
                adapter.align_controls(
                    &mut text,
                    &source.engine,
                    Some(std::slice::from_ref(&patch)),
                );
            }
            let elapsed = start.elapsed();
            assert_eq!(
                black_box(adapter.stats.input_align_checks),
                if path == 0 { 2_049 } else { 1 }
            );
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
    }
    for (label, samples) in ["full alignment", "retained inputs"]
        .into_iter()
        .zip(&mut times)
    {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}

fn multiline_split(count: usize) -> SplitInputs {
    let editor = || {
        let buffer = TextBuffer::multiline();
        buffer.set("A line of text\n".repeat(12).into());
        buffer
    };
    SplitInputs {
        moving: editor(),
        stationary: (0..count).map(|_| editor()).collect(),
    }
}

fn moving_input(source: &Source<SplitInputs>) -> usize {
    source.adapter.input_align_indices[0]
}

#[test]
fn parent_scroll_preserves_local_editor_scrollbars_and_handles_an_external_range_change() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(multiline_split(40), clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let frame = |source: &mut Source<SplitInputs>, scene: &mut Scene, text: &mut TextContext| {
        source.render_frame(scene, text, (560, 240), 1.).unwrap();
    };
    frame(&mut source, &mut scene, &mut text);
    let moving = moving_input(&source);
    let id = source.adapter.placed[moving].node_id;
    assert!(source.adapter.placed[moving].rect[0] < 220.);
    let entity = source.adapter.reverse[&id];
    source.adapter.scroll_input_to(entity, 1, 24.);
    frame(&mut source, &mut scene, &mut text);
    let initial = source.adapter.placed[moving].scroll;
    assert_eq!(initial.offset[1], 24.);
    assert!(initial.range[1] > 24.);
    let stationary = stationary_first(&source).scroll;

    for time in [16, 32] {
        clock.set(Duration::from_millis(time)).unwrap();
        scroll_left(&mut source);
        frame(&mut source, &mut scene, &mut text);
        let after = source.adapter.placed[moving].scroll;
        assert_eq!(after.offset, initial.offset);
        assert_eq!(after.range, initial.range);
        assert_eq!(after.port[1], initial.port[1] - (time / 16 * 12) as f32);
        assert_eq!(stationary_first(&source).scroll, stationary);
        assert_eq!(source.adapter.stats.flatten_visits, 3);
    }
    assert_eq!(source.adapter.stats.input_align_checks, 1);
    assert_eq!(source.adapter.stats.scroll_visits, 2);

    source.view().stationary[0].set("A single line".to_owned().into());
    clock.set(Duration::from_millis(48)).unwrap();
    scroll_left(&mut source);
    frame(&mut source, &mut scene, &mut text);
    assert_eq!(stationary_first(&source).scroll.scrollable, [false; 2]);
    assert_eq!(source.adapter.stats.input_rebuilds, 1);
    assert_eq!(source.adapter.stats.scroll_visits, 41);
}

#[test]
#[ignore = "manual CPU benchmark for placing a locally scrolling text area"]
fn profile_scroll_projection_with_text_areas() {
    use std::{hint::black_box, time::Instant};

    let mut sources = [
        Source::new(multiline_split(512)),
        Source::new(multiline_split(512)),
    ];
    let mut contexts = [TextContext::new(), TextContext::new()];
    for (source, text) in sources.iter_mut().zip(&mut contexts) {
        source.build_frame(text, 560, 240);
    }
    let mut times = [Vec::with_capacity(160), Vec::with_capacity(160)];
    for step in 0..180 {
        let mut metrics = [None; 2];
        for path in [step % 2, 1 - step % 2] {
            let source = &mut sources[path];
            let text = &mut contexts[path];
            let editor = moving_input(source);
            let adapter = &mut source.adapter;
            let port = adapter.placed[adapter.scroll_indices[0]].node_id;
            let root = adapter.nodes[&source.engine.root()].id;
            adapter.stats = Default::default();
            adapter.placed_indices_changed = false;
            adapter.geometry_dirty = false;
            adapter.scroll_dirty = true;
            let delta = if step % 2 == 0 { 12. } else { 24. };
            adapter.scroll_offsets.set_axis(port, 1, delta);
            adapter.scrollbars.reveal(port, Duration::ZERO);

            let start = Instant::now();
            let patch = if path == 0 {
                adapter.rebuild_placed(root);
                Vec::new()
            } else {
                adapter.project_changed_scrollports()
            };
            assert!(!adapter.reconcile_scroll_offsets(&patch));
            adapter.scroll_offsets.clear_changes();
            let all = 0..adapter.placed.len();
            let projection = if patch.is_empty() {
                std::slice::from_ref(&all)
            } else {
                &patch
            };
            assert!(!adapter.align_controls(text, &source.engine, Some(projection)));
            adapter.update_scrollbar_frame(&source.engine, true, &patch);
            let elapsed = start.elapsed();

            metrics[path] = Some(black_box(adapter.placed[editor].scroll));
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(metrics[0], metrics[1]);
    }
    for (label, samples) in ["full", "local"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[80], samples[152]);
    }
}
