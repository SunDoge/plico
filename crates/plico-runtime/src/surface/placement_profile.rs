use super::*;
use plico::VirtualClock;
use plico::prelude::*;
use plico_renderer::{GesturePhase, WheelDeltaMode, WheelEvent};
use std::{hint::black_box, time::Duration};

const SLOT: &str = "native-paint";

struct Board {
    rows: u64,
    scrollports: u64,
    slot_inside: bool,
    nested: bool,
    scroll_to: Option<(u64, f32)>,
    selected: Option<u64>,
    tint_scrollports: bool,
}

impl Board {
    fn new(rows: u64, scrollports: u64, slot_inside: bool) -> Self {
        Self {
            rows,
            scrollports,
            slot_inside,
            nested: false,
            scroll_to: None,
            selected: None,
            tint_scrollports: false,
        }
    }

    fn scroll(&mut self, cx: &mut UiContext<'_>, port: u64) {
        if let Some((target, offset)) = self.scroll_to
            && target == port
        {
            cx.scroll_to_y(offset);
            self.scroll_to = None;
        }
    }
}

#[component]
fn native_slot(cx: &mut UiContext<'_>) {
    column(cx).key(SLOT).width(480).height(100).shrink(0.).end();
}

impl HostView for Board {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).width(960).height(680).clip(true) + |cx| {
            if !self.slot_inside {
                native_slot(cx);
            }
            for port in 0..self.scrollports {
                column(cx).key(self.rows + port).width(480).height(152).shrink(0.).scroll_y(true)
                    .background(if self.tint_scrollports { Color::Accent } else { Color::Surface }) + |cx|
                {
                    self.scroll(cx, port);
                    if self.slot_inside && port == 0 {
                        native_slot(cx);
                    }
                    if self.nested && port == 0 {
                        column(cx).key("inner-scroll").width(340).height(44).shrink(0.).scroll_y(true) + |cx| {
                            self.scroll(cx, self.scrollports);
                            column(cx).height(132).width(300).shrink(0.)
                                .background(Color::Literal(0xd8b28a)).end();
                        };
                    }
                    for key in 0..32_u64 {
                        column(cx).key(key).width(448).height(16).shrink(0.)
                            .background(Color::Literal(0xbac0e3 + key as u32)).end();
                    }
                };
            }
            for key in 0..self.rows {
                row(cx).key(key).width(920).height(14).shrink(0.).radius(4.).background(Color::Surface) + |cx| {
                    text(cx, "Unchanged content").font_size(12).color(
                        if self.selected == Some(key) { Color::Accent } else { Color::Foreground });
                };
            }
        };
    }
}

#[test]
fn hosted_paint_updates_replace_the_groups_containing_changed_descendants() {
    let mut source = SurfaceSource::new(Board::new(128, 0, false), Picture(picture(190)), SLOT);
    let mut scene = Scene::new();
    let mut full = Scene::new();
    let mut text = TextContext::new();
    let size = (960, 680);
    let scale = 1.5;
    for _ in 0..3 {
        source
            .render_frame(&mut scene, &mut text, size, scale)
            .unwrap();
    }
    let mut previous = scene.flattened().commands;
    for selected in [Some(5), Some(33), Some(35), None] {
        source.source.update(|view| view.selected = selected);
        source
            .render_frame(&mut scene, &mut text, size, scale)
            .unwrap();
        let stats = source.source.frame_diagnostics().backend;
        assert_eq!(stats.layout_runs, 0);
        assert!((1..=2).contains(&stats.placed_node_clones));
        assert!(stats.scene_parts_reused > 0);
        let actual = scene.flattened().commands;
        assert_ne!(actual, previous);
        let nodes = source.source.adapter.presented();
        source.paint_scene(&mut full, &nodes, &mut text, size, scale);
        assert_eq!(actual, full.flattened().commands);
        previous = actual;
    }
}

#[test]
#[ignore = "manual CPU benchmark for hosted paint changes outside the native slot"]
fn profile_hosted_scene_with_paint_updates() {
    let size = (960, 680);
    let pictures = [picture(190), picture(230)];
    for patch in [false, true, true, false] {
        let mut source = SurfaceSource::new(
            Board::new(2048, 0, false),
            Picture(pictures[0].clone()),
            SLOT,
        );
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        for _ in 0..3 {
            source
                .render_frame(&mut scene, &mut text, size, 1.5)
                .unwrap();
        }
        let mut frame = Vec::with_capacity(160);
        let mut paint = Vec::with_capacity(160);
        let mut clones = 0;
        for index in 0..180 {
            if !patch {
                source
                    .source
                    .hosted_render
                    .as_mut()
                    .unwrap()
                    .backend_commits = usize::MAX;
            }
            let parity = index % 2;
            source
                .source
                .update(|view| view.selected = Some([5, 33][parity]));
            source.widget.0 = pictures[parity].clone();
            let start = Instant::now();
            let (_, _, paint_ms) = source
                .render_frame(&mut scene, &mut text, size, 1.5)
                .unwrap();
            let elapsed = start.elapsed();
            black_box(&scene);
            if index >= 20 {
                let stats = source.source.frame_diagnostics().backend;
                assert_eq!(stats.layout_runs, 0);
                assert_eq!(stats.scene_parts_reused > 0, patch);
                frame.push(elapsed.as_secs_f64() * 1e6);
                paint.push(paint_ms * 1000.);
                clones += stats.placed_node_clones;
            }
        }
        frame.sort_unstable_by(f64::total_cmp);
        paint.sort_unstable_by(f64::total_cmp);
        let median = frame.len() / 2;
        eprintln!(
            "2048 rows with highlight updates, patch={patch}, {clones} placement clones, frame p50={:.3} us, paint p50={:.3} us",
            frame[median], paint[median]
        );
    }
}

struct Picture(plico_renderer::WidgetRasterImage);

impl plico_renderer::Widget for Picture {
    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        cx.draw_raster_image(&self.0);
    }
}

fn picture(red: u8) -> plico_renderer::WidgetRasterImage {
    plico_renderer::WidgetRasterImage::from_bitmap(
        &plico::Bitmap::from_rgba(1, 1, vec![red, 48, 96, 255]).unwrap(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reuse {
    None,
    Placement,
    Scene,
}

#[test]
fn hosted_scene_fragments_match_full_paint_after_resize_and_dpi_change() {
    let mut source = SurfaceSource::new(Board::new(128, 0, false), Picture(picture(190)), SLOT);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut previous = None;
    for (size, scale, color) in [
        ((960, 680), 1., 190),
        ((960, 680), 1., 230),
        ((840, 550), 1.5, 190),
        ((840, 550), 1.5, 230),
    ] {
        source.widget.0 = picture(color);
        for _ in 0..3 {
            source
                .render_frame(&mut scene, &mut text, size, scale)
                .unwrap();
        }
        assert!(source.source.frame_diagnostics().backend.scene_parts_reused > 0);
        let retained = scene.flattened().commands;
        if let Some(previous) = &previous {
            assert_ne!(&retained, previous);
        }
        source.source.hosted_render.as_mut().unwrap().retain_scene = false;
        source
            .render_frame(&mut scene, &mut text, size, scale)
            .unwrap();
        assert_eq!(scene.flattened().commands, retained);
        source.source.hosted_render.as_mut().unwrap().retain_scene = true;
        previous = Some(retained);
    }
}

#[test]
fn hosted_scene_keeps_the_scrollport_hint_and_replays_the_same_commands() {
    for (ports, inside, nested) in [
        (1, false, false),
        (1, true, false),
        (2, false, false),
        (1, true, true),
    ] {
        let mut view = Board::new(128, ports, inside);
        view.nested = nested;
        let mut source =
            SurfaceSource::with_clock(view, Picture(picture(190)), SLOT, VirtualClock::default());
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = (960, 680);
        let scale = 1.5;
        for (port, offset) in [
            (0, 0.),
            (ports - 1, 8.),
            (if nested { ports } else { 0 }, 12.),
        ] {
            source
                .source
                .update(|view| view.scroll_to = Some((port, offset)));
            for _ in 0..3 {
                source
                    .render_frame(&mut scene, &mut text, size, scale)
                    .unwrap();
            }
            let stats = source.source.frame_diagnostics().backend;
            assert!(stats.scene_parts_reused > 0);
            let retained = scene.flattened().commands;
            let hint = scene.scroll_paint().expect("retained scrollport hint");
            let expected_offset = if (nested || ports > 1) && offset == 12. {
                8.
            } else {
                offset
            };
            assert_eq!(hint.offset, [0., -f64::from(expected_offset) * scale]);
            let port_commands = scene.commands[hint.clip..=hint.close].to_vec();
            let nodes = source.try_build_frame(&mut text, size.0, size.1).unwrap();
            source.paint_scene(&mut scene, &nodes, &mut text, size, scale);
            let full_hint = scene.scroll_paint().expect("full scrollport hint");
            assert_eq!(hint.offset, full_hint.offset);
            assert_eq!(
                scene.commands[full_hint.clip..=full_hint.close],
                port_commands
            );
            assert_eq!(scene.flattened().commands, retained);
        }
    }
}

fn wheel(y: f64, delta: f64) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position: Point { x: 32., y },
        delta_x: 0.,
        delta_y: delta,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Default::default(),
    })
}

#[test]
fn hosted_scene_patches_moving_scrollports_without_rebuilding_static_siblings() {
    for (ports, inside, nested, points) in [
        (2, false, false, [130., 300.]),
        (1, true, true, [121., 146.]),
    ] {
        let clock = VirtualClock::default();
        let mut view = Board::new(128, ports, inside);
        view.nested = nested;
        let mut source =
            SurfaceSource::with_clock(view, Picture(picture(190)), SLOT, clock.clone());
        source.source.set_reduced_motion(true);
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let mut full = Scene::new();
        let size = (960, 680);
        let scale = 1.5;
        for _ in 0..3 {
            source
                .render_frame(&mut scene, &mut text, size, scale)
                .unwrap();
        }
        let mut previous = scene.flattened().commands;
        for index in 0..4 {
            clock.advance(Duration::from_millis(16)).unwrap();
            source
                .source
                .update(|view| view.selected = Some(if index % 2 == 0 { 5 } else { 14 }));
            for point in points {
                assert!(source.handle_event(wheel(point, 4.)).handled);
            }
            source.widget.0 = picture(190 + index);
            source
                .render_frame(&mut scene, &mut text, size, scale)
                .unwrap();
            let stats = source.source.frame_diagnostics().backend;
            assert!(
                stats.scene_parts_reused > 0,
                "no reuse for nested={nested}, step {index}"
            );
            let paint_updates = if index == 0 { 1 } else { 2 };
            assert_eq!(
                stats.placed_node_clones,
                stats.flatten_visits + paint_updates
            );
            assert!(stats.placed_node_clones > 0 && stats.placed_node_clones < 100);
            let actual = scene.flattened().commands;
            assert_ne!(actual, previous);
            let nodes = source.source.adapter.presented();
            source.paint_scene(&mut full, &nodes, &mut text, size, scale);
            assert_eq!(actual, full.flattened().commands);
            assert_eq!(
                scene.scroll_paint().unwrap().offset,
                full.scroll_paint().unwrap().offset
            );
            previous = actual;
        }
        source.source.update(|view| view.tint_scrollports = true);
        assert!(source.handle_event(wheel(points[0], 4.)).handled);
        source
            .render_frame(&mut scene, &mut text, size, scale)
            .unwrap();
        let stats = source.source.frame_diagnostics().backend;
        assert_eq!(stats.flatten_patches, 0);
        assert_eq!(stats.scene_parts_reused, 0);
        let nodes = source.source.adapter.presented();
        source.paint_scene(&mut full, &nodes, &mut text, size, scale);
        assert_eq!(scene.flattened().commands, full.flattened().commands);

        source.source.update(|view| view.rows += 1);
        source
            .render_frame(&mut scene, &mut text, size, scale)
            .unwrap();
        assert_eq!(
            source.source.frame_diagnostics().backend.scene_parts_reused,
            0
        );
    }
}

#[test]
#[ignore = "manual CPU benchmark for two moving scrollports in a hosted scene"]
fn profile_hosted_scene_while_scrolling() {
    let size = (960, 680);
    let scale = 1.5;
    let pictures = [picture(190), picture(230)];
    for (highlight, patch) in [
        (false, false),
        (false, true),
        (false, true),
        (false, false),
        (true, false),
        (true, true),
        (true, true),
        (true, false),
    ] {
        let clock = VirtualClock::default();
        let view = Board::new(2048, 2, false);
        let mut source =
            SurfaceSource::with_clock(view, Picture(pictures[0].clone()), SLOT, clock.clone());
        source.source.set_reduced_motion(true);
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        for _ in 0..3 {
            source
                .render_frame(&mut scene, &mut text, size, scale)
                .unwrap();
        }
        let mut timings = Vec::with_capacity(160);
        let mut clones = 0;
        for index in 0..180 {
            if !patch {
                // Force the pre-optimization path on visible scroll damage.
                source
                    .source
                    .hosted_render
                    .as_mut()
                    .unwrap()
                    .backend_commits = usize::MAX;
            }
            let delta = if index % 2 == 0 { 4. } else { -4. };
            clock.advance(Duration::from_millis(16)).unwrap();
            for y in [130., 300.] {
                assert!(source.handle_event(wheel(y, delta)).handled);
            }
            if highlight {
                source
                    .source
                    .update(|view| view.selected = Some([5, 14][index % 2]));
            }
            source.widget.0 = pictures[index % 2].clone();
            let start = Instant::now();
            source
                .render_frame(&mut scene, &mut text, size, scale)
                .unwrap();
            let elapsed = start.elapsed();
            black_box(&scene);
            if index >= 20 {
                let stats = source.source.frame_diagnostics().backend;
                assert_eq!(stats.flatten_patches, 2);
                assert_eq!(stats.scene_parts_reused > 0, patch);
                timings.push(elapsed);
                clones += stats.placed_node_clones;
            }
        }
        timings.sort_unstable();
        let micros = |duration: Duration| duration.as_secs_f64() * 1e6;
        let p50 = micros(timings[timings.len() / 2]);
        let p95 = micros(timings[timings.len() * 95 / 100]);
        eprintln!(
            "2048 rows, two moving scrollports, highlight={highlight}, patch={patch}, {clones} placement clones, p50={p50:.3} us, p95={p95:.3} us"
        );
    }
}

#[test]
#[ignore = "manual CPU benchmark for paint-only rendering of hosted widgets"]
fn profile_hosted_placement_snapshot() {
    for (rows, ports) in [(128, 0), (2048, 0), (2048, 1), (2048, 2)] {
        let pictures = [picture(190), picture(230)];
        let view = Board::new(rows, ports, false);
        let mut source = SurfaceSource::new(view, Picture(pictures[0].clone()), SLOT);
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        let size = (960, 680);
        source
            .render_frame(&mut scene, &mut text, size, 1.25)
            .unwrap();
        assert!(source.viewport_rect().is_some());
        let mut reference = [None, None];
        for reuse in [
            Reuse::None,
            Reuse::Placement,
            Reuse::Scene,
            Reuse::Scene,
            Reuse::Placement,
            Reuse::None,
        ] {
            source.source.hosted_render = None;
            let mut timings = Vec::with_capacity(160);
            let mut clones = 0;
            let mut reused_parts = 0;
            for index in 0..180 {
                source.widget.0 = pictures[index % 2].clone();
                let start = Instant::now();
                source
                    .render_frame(&mut scene, &mut text, size, 1.25)
                    .unwrap();
                match reuse {
                    // The old paint path dropped the owned snapshot each frame.
                    Reuse::None => source.source.hosted_render = None,
                    Reuse::Placement => {
                        source.source.hosted_render.as_mut().unwrap().retain_scene = false;
                    }
                    Reuse::Scene => {}
                }
                let elapsed = start.elapsed();
                black_box(&scene);
                if index == 19 {
                    let commands = scene.flattened().commands;
                    if let Some(expected) = &reference[1] {
                        assert_eq!(&commands, expected);
                    } else {
                        reference[1] = Some(commands);
                    }
                }
                if index == 20 {
                    let commands = scene.flattened().commands;
                    if let Some(expected) = &reference[0] {
                        assert_eq!(&commands, expected);
                    } else {
                        reference[0] = Some(commands);
                    }
                }
                if index >= 20 {
                    timings.push(elapsed);
                    let stats = source.source.frame_diagnostics().backend;
                    clones += stats.placed_node_clones;
                    reused_parts += stats.scene_parts_reused;
                }
            }
            if reuse == Reuse::None {
                assert!(clones >= rows as usize * timings.len());
            } else {
                assert_eq!(clones, 0);
            }
            if reuse == Reuse::Scene {
                assert!(reused_parts > 0);
            } else {
                assert_eq!(reused_parts, 0);
            }
            timings.sort_unstable();
            let micros = |duration: Duration| duration.as_secs_f64() * 1e6;
            let p50 = micros(timings[timings.len() / 2]);
            let p95 = micros(timings[timings.len() * 95 / 100]);
            eprintln!(
                "{rows} rows, {ports} scrollports, reuse={reuse:?}, {clones} placement clones, {reused_parts} scene reuses, p50={p50:.3} us, p95={p95:.3} us"
            );
        }
    }
}
