//! Explore a simulated process table and a continuously scrolling CPU chart.
//! @family Showcase
//! @tall

use std::time::Duration;

use plico::drawing::{BezPath, Drawing, Rect, Shape};
use plico_tree::prelude::*;

const ACCENT: Color = Color::Literal(0x17698b);
const TRACE: Color = Color::Literal(0x287ca4);
const PLOT: Color = Color::Literal(0xf3f8fa);
const GRID: Color = Color::Literal(0xd7e6ec);
const WINDOW_SECONDS: i64 = 24;

#[derive(Clone, Copy)]
struct Process {
    name: &'static str,
    pid: u32,
    cpu: u32,
    memory: u32,
}

const PROCESSES: &[Process] = &[
    Process {
        name: "Aurora Browser",
        pid: 1840,
        cpu: 24,
        memory: 1284,
    },
    Process {
        name: "Studio",
        pid: 6216,
        cpu: 12,
        memory: 840,
    },
    Process {
        name: "Window Server",
        pid: 568,
        cpu: 7,
        memory: 198,
    },
    Process {
        name: "Index Worker",
        pid: 9820,
        cpu: 5,
        memory: 94,
    },
    Process {
        name: "Music",
        pid: 3372,
        cpu: 3,
        memory: 216,
    },
    Process {
        name: "Terminal",
        pid: 5044,
        cpu: 1,
        memory: 78,
    },
    Process {
        name: "Sync Service",
        pid: 2312,
        cpu: 2,
        memory: 153,
    },
    Process {
        name: "File Manager",
        pid: 1332,
        cpu: 1,
        memory: 124,
    },
    Process {
        name: "Preview",
        pid: 4236,
        cpu: 2,
        memory: 187,
    },
    Process {
        name: "Notes",
        pid: 4672,
        cpu: 0,
        memory: 114,
    },
    Process {
        name: "Clipboard",
        pid: 1248,
        cpu: 0,
        memory: 28,
    },
    Process {
        name: "Print Service",
        pid: 888,
        cpu: 0,
        memory: 32,
    },
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Processes,
    Performance,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Sort {
    Name,
    #[default]
    Cpu,
    Memory,
}

#[derive(Default)]
struct Monitor {
    page: Page,
    sort: Sort,
    reversed: bool,
    table: TableState,
    query: String,
    tour: Option<Duration>,
    paused: Option<Duration>,
}

const TOUR: &[(Duration, Page, Option<u32>)] = &[
    (Duration::ZERO, Page::Processes, None),
    (Duration::from_millis(900), Page::Processes, Some(1840)),
    (Duration::from_millis(2500), Page::Performance, None),
    (Duration::from_millis(5500), Page::Processes, None),
];

fn sample(second: i64) -> f64 {
    let jitter = (second * 73 + 431).rem_euclid(19) as f64;
    let wave = (second as f64 * 0.61).sin() * 7. + (second as f64 * 0.22).cos() * 6.;
    let burst = match second.rem_euclid(17) {
        6 => 38.,
        7 => 22.,
        8 => 9.,
        _ => 0.,
    };
    25. + jitter + wave + burst
}

fn paint_cpu(paused: &Option<Duration>, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let width = f64::from(frame.size.width);
    let height = f64::from(frame.size.height);
    let animated = paused.is_none() && !frame.reduce_motion;
    let time = paused.unwrap_or(frame.now).as_secs_f64();
    let time = if frame.reduce_motion {
        time.floor()
    } else {
        time
    };
    for fraction in [0.25, 0.5, 0.75] {
        let y = (height * fraction).floor();
        drawing.fill(Rect::new(0., y, width, y + 1.).to_path(0.1), GRID);
    }

    let newest = time.floor() as i64;
    let oldest = newest - WINDOW_SECONDS;
    let value_at = |t: f64| {
        let second = t.floor() as i64;
        let phase = t.fract().rem_euclid(1.);
        sample(second) * (1. - phase) + sample(second + 1) * phase
    };
    let start = time - WINDOW_SECONDS as f64;
    let y = |value: f64| height * (1. - value / 100.);
    let mut trace = BezPath::new();
    trace.move_to((0., y(value_at(start))));
    for second in (oldest + 1)..=newest {
        let x = (second as f64 - start) / WINDOW_SECONDS as f64 * width;
        trace.line_to((x, y(sample(second))));
    }
    trace.line_to((width, y(value_at(time))));
    let mut area = trace.clone();
    area.line_to((width, height));
    area.line_to((0., height));
    area.close_path();
    drawing.fill_with_opacity(area, TRACE, 0.17);
    drawing.stroke(trace, TRACE, 1.8);
    animated
}

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(Monitor::default, |state, ui| {
        let now = ui.now();
        let mut tour_step = None;
        if let Some(start) = state.tour {
            let elapsed = now.saturating_sub(start);
            let index = TOUR.partition_point(|(at, ..)| *at <= elapsed) - 1;
            let (_, page, pid) = TOUR[index];
            state.page = page;
            state.table.selected = pid.map(|pid| (pid as u64).into());
            if let Some((next, ..)) = TOUR.get(index + 1) {
                tour_step = Some(index);
                ui.request_rebuild_at(start + *next);
            } else {
                state.tour = None;
            }
        }

        let compact = ui.viewport_width() < 600.;
        let split = ui.viewport_width() >= 780.;
        let table_height = (ui.viewport_size()[1] - 244.).clamp(135., 340.);
        column()
            .width_full()
            .max_width(1100.)
            .padding(if compact { 10. } else { 14. })
            .gap(8.)
            .radius(9.)
            .border(1., Color::Border)
            .background(Color::Surface)
            .show(ui, |ui| {
                header(ui, state, now, compact);
                match state.page {
                    Page::Processes => {
                        let second = now.as_secs();
                        ui.request_rebuild_at(Duration::from_secs(second + 1));
                        process_page(ui, state, compact, split, table_height, second);
                    }
                    Page::Performance => performance_page(ui, state, now, table_height),
                }
                row()
                    .width_full()
                    .justify(Justify::SpaceBetween)
                    .show(ui, |ui| {
                        let status = if state.tour.is_some() {
                            match tour_step {
                                Some(1) => "Tour · Inspect a process",
                                Some(2) => "Tour · Watch CPU activity",
                                _ => "Tour · Browse processes",
                            }
                        } else {
                            "Simulation"
                        };
                        text(status).font_size(11.).color(Color::Muted).show(ui);
                        text("Sampling every second")
                            .font_size(11.)
                            .color(Color::Muted)
                            .show(ui);
                    });
            });
    });
}

fn header(ui: &mut Ui<'_>, state: &mut Monitor, now: Duration, compact: bool) {
    row()
        .width_full()
        .align(Align::Center)
        .gap(8.)
        .show(ui, |ui| {
            row().grow(1.).align(Align::Center).gap(7.).show(ui, |ui| {
                box_().size(12., 12.).radius(4.).background(ACCENT).show(ui);
                text("System monitor").font_size(14.).weight(650).show(ui);
            });
            if !compact && state.page == Page::Processes {
                process_search(ui, state, 240.);
            }
            let touring = state.tour.is_some();
            if button(if touring { "Stop tour" } else { "Play tour" })
                .key("tour")
                .primary()
                .background(ACCENT)
                .show(ui)
                .clicked()
            {
                state.tour = (!touring).then_some(now);
                if !touring {
                    state.paused = None;
                    state.query.clear();
                }
                ui.request_rebuild();
            }
        });
    let mut tab = usize::from(state.page == Page::Performance);
    tabs(&mut tab, &["Processes", "Performance"])
        .aria_label("Monitor views")
        .show(ui);
    let page = [Page::Processes, Page::Performance][tab];
    if page != state.page {
        state.tour = None;
        state.page = page;
        ui.request_rebuild();
    }
}

fn process_search(ui: &mut Ui<'_>, state: &mut Monitor, width: f32) {
    let previous = state.query.clone();
    search_field("Search processes", &mut state.query)
        .placeholder("Search name or PID")
        .width(width)
        .show(ui);
    if state.query != previous {
        state.tour = None;
        state.table.selected = None;
        ui.request_rebuild();
    }
}

fn machine_metrics(ui: &mut Ui<'_>, second: u64, compact: bool) {
    let usage = format!("{:.0}%", sample(second as i64));
    let metrics = [
        ("CPU", usage.as_str(), "3.6 GHz", ACCENT, 0.40),
        (
            "Memory",
            "12.6 GB",
            "32 GB total",
            Color::Literal(0x7f67ad),
            0.39,
        ),
        (
            "Disk",
            "20.1 MB/s",
            "Read + write",
            Color::Literal(0xb46d24),
            0.25,
        ),
        (
            "Network",
            "21.5 MB/s",
            "In + out",
            Color::Literal(0x478777),
            0.31,
        ),
        ("GPU", "36%", "53 °C", Color::Literal(0xae6075), 0.36),
    ];
    row().width_full().gap(6.).show(ui, |ui| {
        for (name, value, caption, color, ratio) in
            metrics.into_iter().take(if compact { 3 } else { 5 })
        {
            column()
                .key(name)
                .grow(1.)
                .min_width(0.)
                .padding(7.)
                .gap(4.)
                .radius(6.)
                .border(1., Color::Border)
                .background(Color::Panel)
                .show(ui, |ui| {
                    text(name).font_size(11.).color(Color::Muted).show(ui);
                    text(value)
                        .font_size(if compact { 12. } else { 16. })
                        .weight(650)
                        .ellipsis(true)
                        .show(ui);
                    if compact {
                        row()
                            .width_full()
                            .height(2.)
                            .radius(1.)
                            .background(Color::Border)
                            .show(ui, |ui| {
                                box_()
                                    .width_percent(ratio * 100.)
                                    .height(2.)
                                    .radius(1.)
                                    .background(color)
                                    .show(ui);
                            });
                    } else {
                        let phase = (ratio * 100.) as i64;
                        canvas((second as i64 + phase, color), paint_sparkline)
                            .width_full()
                            .height(17.)
                            .show(ui);
                        text(caption).font_size(10.).color(Color::Muted).show(ui);
                    }
                });
        }
    });
}

fn paint_sparkline(
    (second, color): &(i64, Color),
    frame: CanvasFrame,
    drawing: &mut Drawing,
) -> bool {
    let width = f64::from(frame.size.width);
    let height = f64::from(frame.size.height);
    let mut trace = BezPath::new();
    for step in 0..=16 {
        let x = f64::from(step) * width / 16.;
        let y = height * (0.95 - sample(*second - 16 + i64::from(step)) / 100.);
        if step == 0 {
            trace.move_to((x, y));
        } else {
            trace.line_to((x, y));
        }
    }
    let mut area = trace.clone();
    area.line_to((width, height));
    area.line_to((0., height));
    area.close_path();
    drawing.fill_with_opacity(area, *color, 0.12);
    drawing.stroke(trace, *color, 1.);
    false
}

fn process_page(
    ui: &mut Ui<'_>,
    state: &mut Monitor,
    compact: bool,
    split: bool,
    height: f32,
    second: u64,
) {
    let cpu = |process: &Process| {
        let variation = (second * 3 + u64::from(process.pid)) % 5;
        process.cpu.saturating_add_signed(variation as i32 - 2)
    };
    if compact {
        process_search(ui, state, (ui.viewport_width() - 58.).max(170.));
    }
    machine_metrics(ui, second, compact);
    row()
        .width_full()
        .gap(4.)
        .align(Align::Center)
        .show(ui, |ui| {
            text("Process list").font_size(12.).weight(650).show(ui);
            box_().grow(1.).show(ui);
            if !compact {
                text("Sort by").font_size(11.).color(Color::Muted).show(ui);
            }
            for (sort, label) in [
                (Sort::Name, "Name"),
                (Sort::Cpu, "CPU"),
                (Sort::Memory, "Memory"),
            ] {
                let active = sort == state.sort;
                let label = if active {
                    let ascending = (sort == Sort::Name) != state.reversed;
                    format!("{label} {}", if ascending { "↑" } else { "↓" })
                } else {
                    label.into()
                };
                if button(label)
                    .key(sort as u8)
                    .ghost()
                    .font_size(12.)
                    .show(ui)
                    .clicked()
                {
                    state.tour = None;
                    state.reversed = active && !state.reversed;
                    state.sort = sort;
                    ui.request_rebuild();
                }
            }
        });

    let query = state.query.trim().to_ascii_lowercase();
    let mut rows: Vec<_> = PROCESSES
        .iter()
        .filter(|process| {
            query.is_empty()
                || process.name.to_ascii_lowercase().contains(&query)
                || process.pid.to_string().contains(&query)
        })
        .collect();
    rows.sort_by(|a, b| {
        let order = match state.sort {
            Sort::Name => a.name.cmp(b.name),
            Sort::Cpu => cpu(b).cmp(&cpu(a)),
            Sort::Memory => b.memory.cmp(&a.memory),
        };
        let order = if state.reversed {
            order.reverse()
        } else {
            order
        };
        order.then_with(|| a.pid.cmp(&b.pid))
    });

    let layout = if split {
        row().align(Align::Start)
    } else {
        column()
    };
    layout.width_full().gap(8.).show(ui, |ui| {
        let list = if split {
            column().grow(1.).min_width(0.)
        } else {
            column().width_full()
        };
        list.show(ui, |ui| {
            render_process_table(ui, state, compact, height, &rows, cpu)
        });
        process_detail(ui, state, split, height, cpu);
    });
}

fn render_process_table(
    ui: &mut Ui<'_>,
    state: &mut Monitor,
    compact: bool,
    height: f32,
    rows: &[&Process],
    cpu: impl Fn(&Process) -> u32,
) {
    let mut cpu_column = TableColumnSpec::new("cpu", "CPU");
    let mut memory = TableColumnSpec::new("memory", "Memory");
    let mut pid = TableColumnSpec::new("pid", "PID");
    cpu_column.width = 42.;
    memory.width = 70.;
    pid.width = 52.;
    let mut io = TableColumnSpec::new("io", "I/O");
    io.width = 77.;
    let columns = [
        TableColumnSpec::new("name", "Process"),
        cpu_column,
        memory,
        pid,
        io,
    ];
    if rows.is_empty() {
        column()
            .height(height)
            .width_full()
            .padding(12.)
            .gap(5.)
            .radius(6.)
            .border(1., Color::Border)
            .background(Color::Panel)
            .show(ui, |ui| {
                text("No matching processes").weight(650).show(ui);
                text("Try a different name or PID.")
                    .font_size(12.)
                    .color(Color::Muted)
                    .show(ui);
            });
        return;
    }
    let previous_selection = state.table.selected;
    ui.keyed("process-table", |ui| {
        data_table().height(height).aria_label("Processes").rows(
            ui,
            &mut state.table,
            &columns[..if compact { 3 } else { 5 }],
            rows.len(),
            |index| (rows[index].pid as u64).into(),
            |index| rows[index].name.into(),
            |ui, index, column| {
                let process = rows[index];
                match column {
                    0 => text(process.name).font_size(13.).ellipsis(true).show(ui),
                    1 => fmt!("{}%", cpu(process)).font_size(12.).show(ui),
                    2 => fmt!("{} MB", process.memory).font_size(12.).show(ui),
                    3 => fmt!("{}", process.pid)
                        .font_size(12.)
                        .color(Color::Muted)
                        .show(ui),
                    _ => fmt!("{} KB/s", process.memory / 7)
                        .font_size(11.)
                        .color(Color::Muted)
                        .show(ui),
                };
            },
        );
    });
    if previous_selection != state.table.selected {
        state.tour = None;
    }
}

fn process_detail(
    ui: &mut Ui<'_>,
    state: &mut Monitor,
    split: bool,
    height: f32,
    cpu: impl Fn(&Process) -> u32,
) {
    let selected = PROCESSES
        .iter()
        .find(|p| Some((p.pid as u64).into()) == state.table.selected);
    let detail_opacity = ui.animate_to(
        if selected.is_some() { 1. } else { 0. },
        plico::Animation::tween(Duration::from_millis(150), plico::Easing::EaseOut),
    );
    let panel = if split {
        column().width(218.).height(height)
    } else {
        column().width_full().height(66.)
    };
    panel
        .padding(10.)
        .gap(6.)
        .radius(7.)
        .border(1., Color::Border)
        .background(Color::Panel)
        .show(ui, |ui| {
            if let Some(process) = selected {
                row().align(Align::Center).gap(6.).show(ui, |ui| {
                    text(process.name)
                        .weight(650)
                        .font_size(14.)
                        .opacity(detail_opacity)
                        .show(ui);
                    if button("Close")
                        .key("close-detail")
                        .ghost()
                        .font_size(12.)
                        .show(ui)
                        .clicked()
                    {
                        state.table.selected = None;
                        state.tour = None;
                        ui.request_rebuild();
                    }
                });
                if split {
                    column().opacity(detail_opacity).gap(5.).show(ui, |ui| {
                        for (label, value) in [
                            ("PID", process.pid.to_string()),
                            ("CPU", format!("{}%", cpu(process))),
                            ("Memory", format!("{} MB", process.memory)),
                        ] {
                            row()
                                .key(label)
                                .width_full()
                                .padding_y(4.)
                                .justify(Justify::SpaceBetween)
                                .show(ui, |ui| {
                                    text(label).color(Color::Muted).font_size(12.).show(ui);
                                    text(value).font_size(12.).weight(600).show(ui);
                                });
                        }
                    });
                } else {
                    fmt!(
                        "PID {}  ·  CPU {}%  ·  {} MB RAM",
                        process.pid,
                        cpu(process),
                        process.memory
                    )
                    .color(Color::Muted)
                    .font_size(12.)
                    .opacity(detail_opacity)
                    .show(ui);
                }
            } else {
                if split {
                    text("System overview").weight(650).font_size(14.).show(ui);
                    for (title, value) in [
                        ("Processor", "8 cores · 3.6 GHz"),
                        ("Installed memory", "32 GB"),
                        ("System drive", "1 TB NVMe"),
                    ] {
                        column().key(title).gap(3.).padding_y(4.).show(ui, |ui| {
                            text(title).font_size(11.).color(Color::Muted).show(ui);
                            text(value).font_size(13.).show(ui);
                        });
                    }
                }
                text("Select a process to inspect it.")
                    .font_size(13.)
                    .color(Color::Muted)
                    .show(ui);
            }
        });
}

fn performance_page(ui: &mut Ui<'_>, state: &mut Monitor, now: Duration, height: f32) {
    let second = state.paused.unwrap_or(now).as_secs();
    if state.paused.is_none() {
        ui.request_rebuild_at(Duration::from_secs(second + 1));
    }
    machine_metrics(ui, second, ui.viewport_width() < 600.);
    row()
        .width_full()
        .align(Align::Center)
        .gap(6.)
        .show(ui, |ui| {
            column().grow(1.).gap(3.).show(ui, |ui| {
                text("CPU utilization").weight(650).font_size(14.).show(ui);
                fmt!("{:.0}%", sample(second as i64))
                    .weight(700)
                    .font_size(32.)
                    .show(ui);
            });
            if button(if state.paused.is_some() {
                "Resume"
            } else {
                "Pause"
            })
            .key("pause-chart")
            .show(ui)
            .clicked()
            {
                state.tour = None;
                state.paused = state.paused.is_none().then_some(now);
                ui.request_rebuild();
            }
        });
    canvas(state.paused, paint_cpu)
        .width_full()
        .height(height)
        .radius(8.)
        .clip(true)
        .background(PLOT)
        .show(ui);
    row()
        .width_full()
        .justify(Justify::SpaceBetween)
        .show(ui, |ui| {
            text("24 seconds ago")
                .font_size(12.)
                .color(Color::Muted)
                .show(ui);
            text(if state.paused.is_some() {
                "Paused"
            } else {
                "Now"
            })
            .font_size(12.)
            .color(Color::Muted)
            .show(ui);
        });
}
