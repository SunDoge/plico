//! Full scene encoding and cache-reuse costs. CPU only; no GPU or window.
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::prelude::*;
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[path = "../../../tests/support/counted_allocator.rs"]
mod counted_allocator;

#[global_allocator]
static ALLOCATOR: counted_allocator::Counted<true> = counted_allocator::Counted;

#[derive(usage_rs::Cli)]
#[usage(about = "Measure full scene encoding, declaration and cache reuse")]
struct Options {
    #[usage(long, default = "120")]
    samples: usize,
    #[usage(long)]
    rows: Option<usize>,
    /// Synthetic tall viewport that fits every row.
    #[usage(long)]
    unculled: bool,
    /// Count allocations in the measured frames.
    #[usage(long)]
    allocations: bool,
    /// Include an explicit export to flat paint commands in each measured frame.
    #[usage(long)]
    flatten: bool,
}
#[derive(Clone, Copy, Debug)]
enum Case {
    Idle,
    Redeclare,
    ColorOne,
    ColorAll,
    Theme,
    TextOne,
    SizeOne,
    Opacity,
    Structure,
}
struct App {
    rows: usize,
    case: Case,
    flip: bool,
    calls: usize,
}
impl TreeView for App {
    fn theme(&self) -> Theme {
        let mut theme = Theme::light();
        if self.flip && matches!(self.case, Case::Theme) {
            theme.panel = 0x334455;
        }
        theme
    }

    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        let alpha = if self.flip && matches!(self.case, Case::Opacity) { 0.8 } else { 1. };
        column().size_full().clip(true).opacity(alpha).show(ui, |ui| {
            for index in 0..self.rows {
                let first = index == 0;
                let colored = self.flip
                    && (matches!(self.case, Case::ColorAll)
                        || first && matches!(self.case, Case::ColorOne));
                let fill = if colored { Color::Accent } else { Color::Panel };
                let width = if first && self.flip && matches!(self.case, Case::SizeOne) { 781. } else { 780. };
                let label = if first && self.flip && matches!(self.case, Case::TextOne) {
                    "Retained row B"
                } else {
                    "Retained row A"
                };
                row().key(index).width(width).height(24.).shrink(0.).background(fill).show(ui, |ui| {
                    text(label).show(ui);
                });
            }
            if self.flip && matches!(self.case, Case::Structure) {
                text("Conditional child").show(ui);
            }
        });
    }
}
fn percentile(values: &[f64], percentile: f64) -> f64 {
    values[((values.len() - 1) as f64 * percentile).round() as usize]
}
fn run(rows: usize, case: Case, options: &Options) {
    let height = if options.unculled {
        (rows as u32 + 2) * 24
    } else {
        600
    };
    let clock = plico::VirtualClock::default();
    let mut source = TreeSource::with_clock(
        App {
            rows,
            case,
            flip: false,
            calls: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (800, height), 1.)
        .unwrap();
    let mut total = Vec::with_capacity(options.samples);
    let mut encode = Vec::with_capacity(options.samples);
    let mut allocs = 0;
    let mut bytes = 0;
    let mut build_us = 0.;
    let mut layout_runs = 0;
    let mut paint_runs = 0;
    let mut show_calls = 0;
    let mut flattened_commands = 0;
    let mut verified = 0;
    for frame in 0..options.samples + 20 {
        clock.advance(Duration::from_millis(16)).unwrap();
        if !matches!(case, Case::Idle) {
            source.update(|view| view.flip = frame % 2 == 0);
        }
        let calls = source.view().calls;
        let mut render = || {
            let result = source.render_frame(&mut scene, &mut text, (800, height), 1.);
            if options.flatten && result.is_ok() {
                black_box(scene.flattened());
            }
            result
        };
        let start = Instant::now();
        let result = if options.allocations && frame >= 20 {
            let (result, calls, requested) = counted_allocator::measure(render);
            allocs += calls;
            bytes += requested;
            result
        } else {
            render()
        };
        let elapsed = start.elapsed().as_secs_f64() * 1e6;
        let (_, build_ms, scene_ms) = result.unwrap();
        if !matches!(case, Case::Idle) {
            assert_eq!(
                source.tree.last_created_nodes(),
                usize::from(matches!(case, Case::Structure) && source.view().flip),
                "{case:?} frame {frame}",
            );
        }
        if matches!(case, Case::Theme) {
            assert_eq!(source.tree.last_layout_runs(), 0);
        }
        if matches!(case, Case::Idle | Case::Redeclare) {
            assert_eq!(source.tree.last_layout_runs(), 0);
            assert_eq!(source.tree.last_paint_runs(), 0);
            assert_eq!(
                source.view().calls - calls,
                usize::from(matches!(case, Case::Redeclare))
            );
        } else {
            assert!(source.tree.last_paint_runs() > 0);
        }
        if frame >= 20 {
            total.push(elapsed);
            encode.push(scene_ms * 1000.);
            build_us += build_ms * 1000.;
            layout_runs += source.tree.last_layout_runs();
            paint_runs += source.tree.last_paint_runs();
            show_calls += source.view().calls - calls;
            if frame == 20 {
                flattened_commands = scene.flattened().commands.len();
            }
        } else if frame < 8 {
            // Compare the retained result with a freshly laid-out and painted Tree.
            let app = source.view();
            let mut fresh = TreeSource::with_clock(
                App {
                    rows,
                    case,
                    flip: app.flip,
                    calls: 0,
                },
                clock.clone(),
            );
            let mut full = Scene::new();
            fresh
                .render_frame(&mut full, &mut text, (800, height), 1.)
                .unwrap();
            assert_eq!(
                scene.flattened().commands,
                full.flattened().commands,
                "{case:?} frame {frame}"
            );
            verified += 1;
        }
    }
    let n = options.samples as f64;
    total.sort_by(f64::total_cmp);
    encode.sort_by(f64::total_cmp);
    let allocation_columns = if options.allocations {
        format!("{:.2},{:.2}", allocs as f64 / n, bytes as f64 / n)
    } else {
        ",".into()
    };
    println!(
        "{rows},{},{case:?},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{layout_runs},{paint_runs},{show_calls},{flattened_commands},{verified},{:.3},{allocation_columns}",
        if options.unculled { "tall" } else { "viewport" },
        options.samples,
        percentile(&total, 0.5),
        percentile(&total, 0.95),
        build_us / n,
        encode.iter().sum::<f64>() / n,
        percentile(&encode, 0.5),
        percentile(&encode, 0.95),
        percentile(&total, 0.99),
    );
}
fn main() {
    let options = Options::parse();
    assert!(options.samples > 0 && options.rows != Some(0));
    println!(
        "rows,visibility,case,samples,total_p50_us,total_p95_us,build_mean_us,scene_mean_us,scene_p50_us,scene_p95_us,layout_runs,paint_runs,show_calls,flattened_commands_first_sample,verified_frames,total_p99_us,allocs_per_frame,bytes_per_frame"
    );
    for rows in options
        .rows
        .map_or_else(|| vec![100, 1000, 4000], |rows| vec![rows])
    {
        for case in [
            Case::Idle,
            Case::Redeclare,
            Case::ColorOne,
            Case::ColorAll,
            Case::Theme,
            Case::TextOne,
            Case::SizeOne,
            Case::Opacity,
            Case::Structure,
        ] {
            run(rows, case, &options);
        }
    }
}
