//! CPU-only scroll declaration experiment. No window, GPU submission or sleeps.
use plico::VirtualClock;
use plico_renderer::{
    FrameSource, GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, Scene, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{TreeSource, prelude::*};
use std::time::{Duration, Instant};
struct Demo {
    labels: Vec<String>,
    observe: bool,
    controls: Vec<bool>,
    sliders: Vec<f64>,
    inputs: Vec<String>,
    track_hits: bool,
    sticky_headers: bool,
    selectable: bool,
    split: bool,
    calls: usize,
}
impl Demo {
    #[component]
    fn scrolling_list(&mut self, ui: &mut Ui<'_>) {
        let viewport = scroll().size(300., 240.).shrink(0.);
        if self.observe {
            viewport
                .track_offset()
                .show_with_viewport(ui, |ui, offset, maximum, _| {
                    std::hint::black_box((offset, maximum));
                    component_view(|ui: &mut Ui<'_>| self.rows(ui)).show(ui);
                });
        } else {
            viewport.show(ui, |ui| {
                if self.selectable {
                    column().width_full().selectable(true).show(ui, |ui| {
                        component_view(|ui: &mut Ui<'_>| self.rows(ui)).show(ui)
                    });
                } else {
                    component_view(|ui: &mut Ui<'_>| self.rows(ui)).show(ui);
                }
            });
        }
    }

    #[rustfmt::skip]
    fn rows(&mut self, ui: &mut Ui<'_>) {
        let count = if self.split { 120 } else { self.labels.len() };
        for (id, label) in self.labels.iter().take(count).enumerate() {
            if let Some(value) = self.inputs.get_mut(id) {
                text_input(label.as_str(), value).key(id).size(260., 30.).shrink(0.).placeholder("Input").show(ui);
            } else if let Some(value) = self.sliders.get_mut(id) {
                slider(label.as_str(), value, 0. ..=10.).key(id).height(28.).shrink(0.).step(1.).show(ui);
            } else if self.controls.is_empty() {
                let row = column().key(id).width_full().height(24.).shrink(0.);
                let row = if self.sticky_headers && id % 100 == 0 {
                    row.sticky_header(0.).background(Color::Panel)
                } else {
                    row
                };
                let row = if self.track_hits { row.track_hover() } else { row };
                row.show(ui, |ui| {
                    text(label.as_str()).show(ui);
                });
            } else {
                row().key(id).height(24.).shrink(0.).align(Align::Center).show(ui, |ui| {
                    switch(label.as_str(), &mut self.controls[id]).show(ui);
                });
            }
        }
    }
}

impl TreeView for Demo {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        if self.split {
            row().show(ui, |ui| {
                component_view(|ui: &mut Ui<'_>| self.scrolling_list(ui)).show(ui);
                column().size(250., 240.).shrink(0.).clip(true).show(ui, |ui| {
                    for (id, label) in self.labels.iter().enumerate().skip(120) {
                        column().key(id).height(24.).shrink(0.).show(ui, |ui| {
                            text(label.as_str()).show(ui);
                        });
                    }
                });
            });
        } else {
            column().align(Align::Start).show(ui, |ui| {
                component_view(|ui: &mut Ui<'_>| self.scrolling_list(ui)).show(ui)
            });
        }
    }
}

fn main() {
    println!(
        "mode,p50_us,p95_us,show_calls_per_sample,layout_runs_per_sample,paint_runs_per_sample,hit_p50_us,warm_hit_p50_us,build_p50_us,copy_p50_us,pointer_p50_us"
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
        let mut source = TreeSource::with_clock(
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
                    vec![String::new(); 1000]
                } else {
                    Vec::new()
                },
                track_hits: matches!(mode, "split_hit" | "full_hit"),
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
            assert_eq!(
                source
                    .selected_text()
                    .unwrap()
                    .lines()
                    .filter(|line| !line.is_empty())
                    .count(),
                1000
            );
        }
        let mut times = Vec::new();
        let mut build_times = Vec::new();
        let mut calls = 0;
        let mut layouts = 0;
        let mut paints = 0;
        let mut hit_times = Vec::new();
        let mut warm_hit_times = Vec::new();
        let mut copy_times = Vec::new();
        let mut pointer_times = Vec::new();
        for cycle in 0..22 {
            for frame in 0..10 {
                clock.advance(Duration::from_millis(16)).unwrap();
                let before = source.view().calls;
                let event = UiEvent::Wheel(WheelEvent {
                    position: Point { x: 20., y: 20. },
                    delta_x: 0.,
                    delta_y: if cycle % 2 == 0 { 24. } else { -24. },
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers: Modifiers::empty(),
                });
                source.prepare_for_input(&mut text, &event).unwrap();
                assert!(source.handle_event(event).handled);
                if mode == "forced_declaration" {
                    source.request_rebuild();
                }
                if mode == "select_all" {
                    assert!(source.handle_event(select_all()).handled);
                }
                let start = Instant::now();
                let (_, build_ms, _) = source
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
                    assert!(
                        std::hint::black_box(source.hit_test(Point { x: 20., y: 20. })).is_some()
                    );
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
                let layout_runs = source.tree.last_layout_runs();
                let paint_runs = source.tree.last_paint_runs();
                assert_eq!(layout_runs, 0);
                assert!(paint_runs > 0, "sample must paint moved content");
                if cycle >= 2 {
                    times.push(us);
                    build_times.push(build_ms * 1_000.);
                    calls += declarations;
                    layouts += layout_runs;
                    paints += paint_runs;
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
        build_times.sort_by(f64::total_cmp);
        hit_times.sort_by(f64::total_cmp);
        warm_hit_times.sort_by(f64::total_cmp);
        copy_times.sort_by(f64::total_cmp);
        pointer_times.sort_by(f64::total_cmp);
        println!(
            "{mode},{:.3},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{:.3},{:.3},{:.3}",
            times[100],
            times[190],
            calls as f64 / 200.,
            layouts as f64 / 200.,
            paints as f64 / 200.,
            hit_times.get(100).copied().unwrap_or_default(),
            warm_hit_times.get(100).copied().unwrap_or_default(),
            build_times[100],
            copy_times.get(100).copied().unwrap_or_default(),
            pointer_times.get(100).copied().unwrap_or_default(),
        );
    }
}
