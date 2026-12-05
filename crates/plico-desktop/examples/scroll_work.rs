//! CPU-only scroll declaration experiment. No window, GPU submission or sleeps.
use plico::{VirtualClock, prelude::*};
use plico_desktop::{HostView, Source};
use plico_renderer::{
    FrameSource, GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use std::time::{Duration, Instant};
struct Demo {
    labels: Vec<String>,
    observe: bool,
    controls: Vec<bool>,
    sliders: Vec<f64>,
    inputs: Vec<TextBuffer>,
    sticky_headers: bool,
    selectable: bool,
    split: bool,
    calls: usize,
}
impl Demo {
    #[component]
    fn scrolling_list(&mut self, cx: &mut UiContext) {
        column(cx)
            .width(300.)
            .height(240.)
            .scroll_y(true)
            .selectable(self.selectable)
            + |cx| {
                if self.observe {
                    let _ = cx.scroll_viewport();
                }
                let count = if self.split { 120 } else { self.labels.len() };
                for (id, label) in self.labels.iter().take(count).enumerate() {
                    if let Some(buffer) = self.inputs.get_mut(id) {
                        text_input(cx, label.as_str(), buffer)
                            .key(id)
                            .width(260.)
                            .height(30.)
                            .shrink(0.)
                            .placeholder("Input");
                    } else if let Some(value) = self.sliders.get_mut(id) {
                        step_slider(cx, label.as_str(), value, 0. ..=10., 1.)
                            .key(id)
                            .height(28.)
                            .shrink(0.)
                            .motion(Motion::None);
                    } else if self.controls.is_empty() {
                        let row = column(cx).key(id).height(24.).shrink(0.);
                        let row = if self.sticky_headers && id % 100 == 0 {
                            row.sticky(0.).sticky_push(true)
                        } else {
                            row
                        };
                        row + |cx| {
                            text(cx, label.as_str()).height(24.);
                        };
                    } else {
                        switch(cx, label.as_str(), &mut self.controls[id])
                            .key(id)
                            .height(24.)
                            .shrink(0.)
                            .motion(Motion::None);
                    }
                }
            };
    }
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        self.calls += 1;
        if self.split {
            row(cx)
                + |cx| {
                    self.scrolling_list(cx);
                    column(cx).width(250.).height(240.)
                        + |cx| {
                            for (id, label) in self.labels.iter().enumerate().skip(120) {
                                column(cx).key(id).height(24.).shrink(0.)
                                    + |cx| {
                                        text(cx, label.as_str()).height(24.);
                                    };
                            }
                        };
                };
        } else {
            self.scrolling_list(cx);
        }
    }
}

fn main() {
    println!(
        "mode,p50_us,p95_us,show_calls_per_sample,layout_runs_per_sample,flatten_visits_per_sample,hit_p50_us,warm_hit_p50_us,backend_p50_us,copy_p50_us,pointer_p50_us"
    );
    for mode in [
        "presentation",
        "forced_declaration",
        "observed_scroll",
        "aligned_controls",
        "sticky_headers",
        "split_panes",
        "split_hit",
        "full_hit",
        "selectable",
        "select_all",
        "sliders",
        "inputs",
    ] {
        let clock = VirtualClock::default();
        let mut source = Source::with_clock(
            Demo {
                labels: (0..1000).map(|i| format!("Row {i}")).collect(),
                observe: mode == "observed_scroll",
                controls: if mode == "aligned_controls" {
                    vec![false; 1000]
                } else {
                    Vec::new()
                },
                sliders: if mode == "sliders" {
                    vec![4.; 1000]
                } else {
                    Vec::new()
                },
                inputs: if mode == "inputs" {
                    (0..1000).map(|_| TextBuffer::new()).collect()
                } else {
                    Vec::new()
                },
                sticky_headers: mode == "sticky_headers",
                selectable: matches!(mode, "selectable" | "select_all"),
                split: matches!(mode, "split_panes" | "split_hit"),
                calls: 0,
            },
            clock.clone(),
        );
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (600, 400), 1.)
            .unwrap();
        let select_all = || {
            let shortcut = if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            };
            UiEvent::Key(KeyEvent::logical(KeyPhase::Down, "a", shortcut))
        };
        if mode == "select_all" {
            for (phase, buttons) in [(PointerPhase::Down, 1), (PointerPhase::Up, 0)] {
                source.handle_event(UiEvent::Pointer(PointerEvent {
                    phase,
                    position: Point { x: 20., y: 10. },
                    button: Some(PointerButton::Primary),
                    buttons,
                    modifiers: Modifiers::empty(),
                    properties: Default::default(),
                }));
            }
            assert!(source.handle_event(select_all()).handled);
            assert_eq!(source.selected_text().unwrap().split("\n\n").count(), 1000);
        }
        let mut times = Vec::new();
        let mut backend_times = Vec::new();
        let mut calls = 0;
        let mut layouts = 0;
        let mut flattened = 0;
        let mut hit_times = Vec::new();
        let mut warm_hit_times = Vec::new();
        let mut copy_times = Vec::new();
        let mut pointer_times = Vec::new();
        for cycle in 0..22 {
            assert!(
                source
                    .handle_event(UiEvent::Wheel(WheelEvent {
                        position: Point { x: 20., y: 20. },
                        delta_x: 0.,
                        delta_y: if cycle % 2 == 0 { 480. } else { -480. },
                        delta_mode: WheelDeltaMode::Line,
                        phase: GesturePhase::Changed,
                        modifiers: Modifiers::empty(),
                    }))
                    .handled
            );
            source
                .render_frame(&mut scene, &mut text, (600, 400), 1.)
                .unwrap();
            for frame in 0..10 {
                clock.advance(Duration::from_millis(16)).unwrap();
                if mode == "forced_declaration" {
                    source.request_rebuild();
                }
                if mode == "select_all" {
                    assert!(source.handle_event(select_all()).handled);
                }
                let before = source.view().calls;
                let start = Instant::now();
                source
                    .render_frame(&mut scene, &mut text, (600, 400), 1.)
                    .unwrap();
                let us = start.elapsed().as_secs_f64() * 1e6;
                if mode == "select_all" && cycle >= 2 {
                    let start = Instant::now();
                    std::hint::black_box(source.selected_text().unwrap());
                    copy_times.push(start.elapsed().as_secs_f64() * 1e6);
                }
                if matches!(mode, "split_hit" | "full_hit") {
                    let start = Instant::now();
                    std::hint::black_box(source.hit_test(Point { x: 20., y: 20. }));
                    if cycle >= 2 {
                        hit_times.push(start.elapsed().as_secs_f64() * 1e6);
                        let start = Instant::now();
                        std::hint::black_box(source.hit_test(Point { x: 20., y: 20. }));
                        warm_hit_times.push(start.elapsed().as_secs_f64() * 1e6);
                    }
                }
                let declarations = source.view().calls - before;
                match mode {
                    "presentation" | "aligned_controls" | "sticky_headers" | "split_panes"
                    | "split_hit" | "full_hit" | "selectable" | "select_all" | "sliders"
                    | "inputs" => {
                        assert_eq!(declarations, 0);
                    }
                    "forced_declaration" => assert_eq!(declarations, 1),
                    _ => assert!(declarations <= 1),
                }
                let backend = source.frame_diagnostics().backend;
                assert_eq!(backend.layout_runs, 0);
                if mode == "select_all" {
                    assert_eq!(backend.selection_visits, 0);
                    assert_eq!(backend.selection_rect_builds, 0);
                }
                if mode == "aligned_controls" {
                    assert_eq!(backend.control_metric_reuses, 1000);
                }
                assert!(
                    backend.flatten_visits > 0,
                    "sample must change scroll geometry"
                );
                if cycle >= 2 {
                    times.push(us);
                    backend_times.push(backend.layout_micros);
                    calls += source.view().calls - before;
                    layouts += backend.layout_runs;
                    flattened += backend.flatten_visits;
                    if mode == "inputs" {
                        let start = Instant::now();
                        std::hint::black_box(source.handle_event(UiEvent::Pointer(PointerEvent {
                            phase: PointerPhase::Move,
                            position: Point {
                                x: 280.,
                                y: 20. + f64::from(frame % 2),
                            },
                            button: None,
                            buttons: 0,
                            modifiers: Modifiers::empty(),
                            properties: Default::default(),
                        })));
                        pointer_times.push(start.elapsed().as_secs_f64() * 1e6);
                    }
                }
            }
            assert!(!source.has_anim());
        }
        times.sort_by(f64::total_cmp);
        backend_times.sort_unstable();
        hit_times.sort_by(f64::total_cmp);
        warm_hit_times.sort_by(f64::total_cmp);
        copy_times.sort_by(f64::total_cmp);
        pointer_times.sort_by(f64::total_cmp);
        println!(
            "{mode},{:.3},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{},{:.3},{:.3}",
            times[100],
            times[190],
            calls as f64 / 200.,
            layouts as f64 / 200.,
            flattened as f64 / 200.,
            hit_times.get(100).copied().unwrap_or_default(),
            warm_hit_times.get(100).copied().unwrap_or_default(),
            backend_times[100],
            copy_times.get(100).copied().unwrap_or_default(),
            pointer_times.get(100).copied().unwrap_or_default(),
        );
    }
}
