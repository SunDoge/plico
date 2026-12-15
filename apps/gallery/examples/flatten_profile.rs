//! CPU profiling of retained Tree frames and independent Scene operations.
//! Run: cargo run --release -p gallery --features profiling --example flatten_profile
use plico::VirtualClock;
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, SemanticAction, SemanticRole, TextContext,
    UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::prelude::*;
use std::{
    hint::black_box,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tracing_subscriber::{Layer, layer::Context, prelude::*, registry::LookupSpan};

#[derive(usage_rs::Cli)]
struct Options {
    #[usage(long, default = "120")]
    samples: usize,
    #[usage(long)]
    rows: Option<usize>,
}

#[derive(Default, Clone, Copy)]
struct Counters {
    declare: Duration,
    layout: Duration,
}

struct Timer(Instant);
struct Collector(Arc<Mutex<Counters>>);

impl<S: tracing::Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Collector {
    fn on_enter(&self, id: &tracing::Id, cx: Context<'_, S>) {
        cx.span(id)
            .unwrap()
            .extensions_mut()
            .insert(Timer(Instant::now()));
    }

    fn on_exit(&self, id: &tracing::Id, cx: Context<'_, S>) {
        let span = cx.span(id).unwrap();
        let Timer(start) = span.extensions_mut().remove::<Timer>().unwrap();
        let mut counters = self.0.lock().unwrap();
        match span.name() {
            "frame.declare" => counters.declare += start.elapsed(),
            "frame.layout" => counters.layout += start.elapsed(),
            _ => unreachable!(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Case {
    Idle,
    Redeclare,
    Color,
    Opacity,
    Translate,
    Size,
    Scroll,
    VirtualScroll,
    Structure,
}

struct App {
    rows: usize,
    case: Case,
    flip: bool,
}

impl TreeView for App {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.case == Case::VirtualScroll {
            each(0..self.rows).item_height(24.).height(560.).show(ui, |ui, _| {
                text("Retained row").show(ui);
            });
            return;
        }
        let alpha = if self.flip && self.case == Case::Opacity { 0.8 } else { 1. };
        scroll().size(780., 560.).opacity(alpha).show(ui, |ui| {
            for index in 0..self.rows {
                let change = index == 0 && self.flip;
                let fill = if change && self.case == Case::Color { Color::Accent } else { Color::Panel };
                let width = if change && self.case == Case::Size { 779. } else { 780. };
                let x = if change && self.case == Case::Translate { 3. } else { 0. };
                row().key(index).size(width, 24.).shrink(0.).background(fill).translate(x, 0.).show(ui, |ui| {
                    text("Retained row").show(ui);
                });
            }
            if self.flip && self.case == Case::Structure {
                text("Conditional row").show(ui);
            }
        });
    }
}

fn percentile(samples: &mut [f64], q: f64) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() - 1) as f64 * q).round() as usize]
}

fn microseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1e6
}

#[derive(Default)]
struct Samples {
    total: Vec<f64>,
    nodes: usize,
    build_us: f64,
    scene_us: f64,
    stages: Counters,
}

impl Samples {
    fn print(mut self, rows: usize, case: &str, scene: &Scene) {
        let n = self.total.len() as f64;
        // Time these independently on a settled frame, outside the main samples.
        let mut clone = Vec::new();
        let mut flatten = Vec::new();
        for frame in 0..32 {
            let start = Instant::now();
            let copy = scene.clone();
            let clone_us = microseconds(start.elapsed());
            black_box(&copy);
            let start = Instant::now();
            let flat = scene.flattened();
            let flatten_us = microseconds(start.elapsed());
            black_box(&flat);
            if frame >= 8 {
                clone.push(clone_us);
                flatten.push(flatten_us);
            }
        }
        println!(
            "{rows},{case},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
            self.nodes,
            percentile(&mut self.total, 0.5),
            percentile(&mut self.total, 0.95),
            self.build_us / n,
            microseconds(self.stages.declare) / n,
            microseconds(self.stages.layout) / n,
            self.scene_us / n,
            percentile(&mut clone, 0.5),
            percentile(&mut flatten, 0.5),
        );
    }

    fn measure(
        &mut self,
        source: &mut impl FrameSource,
        scene: &mut Scene,
        text: &mut TextContext,
        size: (u32, u32),
        counters: &Mutex<Counters>,
        collect: bool,
    ) {
        *counters.lock().unwrap() = Counters::default();
        let start = Instant::now();
        let (nodes, build_ms, scene_ms) = source.render_frame(scene, text, size, 1.).unwrap();
        if collect {
            self.total.push(microseconds(start.elapsed()));
            self.nodes = nodes;
            self.build_us += build_ms * 1000.;
            self.scene_us += scene_ms * 1000.;
            let counters = counters.lock().unwrap();
            self.stages.declare += counters.declare;
            self.stages.layout += counters.layout;
        }
    }
}

fn run(rows: usize, case: Case, counters: &Mutex<Counters>, count: usize) {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(
        App {
            rows,
            case,
            flip: false,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut samples = Samples::default();
    let size = (800, 600);
    source
        .render_frame(&mut scene, &mut text, size, 1.)
        .unwrap();
    for frame in 0..count + 40 {
        clock.advance(Duration::from_millis(16)).unwrap();
        let forward = frame % 2 == 0;
        match case {
            Case::Idle => {}
            Case::Scroll | Case::VirtualScroll => {
                let wheel = UiEvent::Wheel(WheelEvent {
                    position: Point { x: 20., y: 20. },
                    delta_x: 0.,
                    delta_y: if forward { 24. } else { -24. },
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers: Modifiers::empty(),
                });
                source.prepare_for_input(&mut text, &wheel).unwrap();
                assert!(source.handle_event(wheel).handled);
            }
            _ => source.update(|view| view.flip = forward),
        }
        samples.measure(
            &mut source,
            &mut scene,
            &mut text,
            size,
            counters,
            frame >= 40,
        );
    }
    samples.print(rows, &format!("{case:?}"), &scene);
}

fn run_gallery(
    page: gallery::Page,
    label: &str,
    resize: bool,
    counters: &Mutex<Counters>,
    count: usize,
) {
    let clock = VirtualClock::default();
    let mut app = gallery::retained_gallery::RetainedGallery::default();
    app.shell.navigation.go(page);
    let mut source = TreeSource::with_clock(app, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut samples = Samples::default();
    for frame in 0..count + 60 {
        clock.advance(Duration::from_millis(16)).unwrap();
        if page == gallery::Page::Motion && frame % 60 == 1 {
            let target = source
                .semantics()
                .node_by_role(SemanticRole::Button, "Animate layout", None)
                .expect("retained motion control")
                .id;
            assert!(source.handle_semantic_action(SemanticAction::Click { target }));
        }
        let size = (1280 + u32::from(resize && frame % 2 == 0), 850);
        samples.measure(
            &mut source,
            &mut scene,
            &mut text,
            size,
            counters,
            frame >= 60,
        );
    }
    samples.print(0, label, &scene);
}

fn main() {
    let options = Options::parse();
    assert!(options.samples > 0 && options.rows.is_none_or(|rows| rows >= 25));
    let counters = Arc::new(Mutex::new(Counters::default()));
    let subscriber = tracing_subscriber::registry().with(Collector(counters.clone()).with_filter(
        tracing_subscriber::filter::filter_fn(|m| {
            m.target() == "plico::perf" && matches!(m.name(), "frame.declare" | "frame.layout")
        }),
    ));
    tracing::subscriber::with_default(subscriber, || {
        println!(
            "rows,case,nodes,frame_p50_us,frame_p95_us,build_mean_us,declaration_mean_us,layout_mean_us,scene_mean_us,scene_clone_p50_us,scene_flatten_p50_us"
        );
        for (page, label, resize) in [
            (gallery::Page::Workspace, "GalleryWorkspaceIdle", false),
            (gallery::Page::Controls, "GalleryControlsIdle", false),
            (gallery::Page::Layout, "GalleryLayoutResize", true),
            (gallery::Page::Motion, "GalleryMotion", false),
        ] {
            run_gallery(page, label, resize, &counters, options.samples);
        }
        for rows in options
            .rows
            .map_or_else(|| vec![200, 2000, 10000], |rows| vec![rows])
        {
            for case in [
                Case::Idle,
                Case::Redeclare,
                Case::Color,
                Case::Opacity,
                Case::Translate,
                Case::Size,
                Case::Scroll,
                Case::VirtualScroll,
                Case::Structure,
            ] {
                run(rows, case, &counters, options.samples);
            }
        }
    });
}
