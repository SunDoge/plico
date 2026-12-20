use plico::{AttachmentPoint, Motion, SvgAsset};
use plico_desktop::{PreviewScenario, PreviewViewport, WindowOptions};
use plico_tree::{fmt, prelude::*, widgets::glass_surface};
use snafu::{ResultExt, Snafu};
use std::{collections::hash_map::RandomState, hash::BuildHasher, path::PathBuf, time::Duration};

mod icons;
mod telemetry;
mod toolbar_motion;

use telemetry::{Host, Sample, Storage, Traffic, traffic_path};

const BACKGROUND: Color = Color::Literal(0x101522);
const CARD: Color = Color::Literal(0x161e2d);
const TRACK: Color = Color::Literal(0x2b3549);
const ACCENT: Color = Color::Literal(0x68e3ce);
const RECEIVE: Color = Color::Literal(0x73c9ff);
const TRANSMIT: Color = Color::Literal(0xb5a0fa);
const RADIUS: f32 = 14.;
const GAP: f32 = 12.;
const DEFAULT_WINDOW: (u32, u32) = (1280, 720);
const SIDEBAR_RATIO: f32 = 0.116;
const SIDEBAR_GUTTER: f32 = 14.;
const SAMPLE_PERIOD: Duration = Duration::from_secs(1);
const TOOLBAR_FACE: Color = Color::Literal(0x252930);
const SEGMENT_SELECTED: Color = Color::Literal(0x4d535d);
const SEGMENT_HOVERED: Color = Color::Literal(0x353b44);
const TOOLBAR_HEIGHT: f32 = 32.;
const SEGMENT_INSET: f32 = 2.;
const SEGMENT_GAP: f32 = 1.;
const SEGMENT_WIDTH: f32 = 73.;
const SEGMENT_HEIGHT: f32 = TOOLBAR_HEIGHT - 2. * SEGMENT_INSET;
static ATMOSPHERE: plico::ShaderAsset = plico::shader_asset!("../assets/atmosphere.wgsl");
const VIEWS: [(&str, &SvgAsset); 4] = [
    ("Overview", &icons::ACTIVITY),
    ("Compute", &icons::CPU),
    ("Network", &icons::NETWORK),
    ("Storage", &icons::HARD_DRIVE),
];

#[derive(usage_rs::Cli)]
#[usage(
    bin = "signal-desk",
    about = "A native Liquid Glass system monitor demo"
)]
struct Options {
    /// Capture a deterministic dashboard image.
    #[usage(long)]
    capture: Option<PathBuf>,
    /// Override the screenshot width in pixels.
    #[usage(long)]
    capture_width: Option<u32>,
    /// Override the screenshot height in pixels.
    #[usage(long)]
    capture_height: Option<u32>,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("Could not open Signal Desk: {source}"))]
    Window { source: plico_desktop::DesktopError },
    #[snafu(display("Could not render the dashboard: {source}"))]
    Render { source: plico_desktop::PreviewError },
    #[snafu(display("Could not save the dashboard: {source}"))]
    Capture { source: plico_desktop::CaptureError },
}

struct Monitor {
    host: usize,
    sidebar_hidden: bool,
    view: usize,
    swap: bool,
    active_only: bool,
    paused: bool,
    opaque: bool,
    settings_open: bool,
    sample: usize,
    next_sample: Duration,
    traffic: [Traffic; telemetry::HOSTS.len()],
}

impl Default for Monitor {
    fn default() -> Self {
        Self::with_seed(0x802c_753a_5cb3_bb13)
    }
}

impl Monitor {
    fn with_seed(seed: u64) -> Self {
        Self {
            host: 0,
            sidebar_hidden: false,
            view: 0,
            swap: false,
            active_only: false,
            paused: false,
            opaque: false,
            settings_open: false,
            sample: 0,
            next_sample: Duration::ZERO,
            traffic: std::array::from_fn(|i| {
                Traffic::new(
                    &telemetry::HOSTS[i],
                    seed ^ (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                )
            }),
        }
    }
}

impl TreeView for Monitor {
    fn theme(&self) -> Theme {
        Theme {
            surface: 0x101522,
            panel: 0x1b2537,
            control: 0x263148,
            control_hover: 0x35415a,
            control_pressed: 0x3f4e67,
            foreground: 0xf0f5fd,
            muted: 0x9cacca,
            border: 0x314057,
            focus: 0x90f1e2,
            accent: 0x68e3ce,
            selection: 0x314c52,
            on_accent: 0x112220,
            ..Theme::dark()
        }
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let [width, height] = ui.viewport_size();
        let compact = width < 1090.;
        let sidebar_available = width >= 900.;
        let sidebar_visible = sidebar_available && !self.sidebar_hidden;
        let sidebar_width = (width * SIDEBAR_RATIO).clamp(136., 172.).round();
        let now = ui.now();
        if !self.paused {
            if now >= self.next_sample {
                if !self.next_sample.is_zero() {
                    self.sample = self.sample.wrapping_add(1);
                    for (history, host) in self.traffic.iter_mut().zip(&telemetry::HOSTS) {
                        history.advance(host);
                    }
                }
                self.next_sample = now.saturating_add(SAMPLE_PERIOD);
            }
            ui.request_rebuild_at(self.next_sample);
        }
        let sample = Sample::new(self.host, self.sample, &self.traffic[self.host]);
        let glass = LiquidGlass {
            enabled: !self.opaque,
            tint: Color::Literal(0x273952),
            tint_opacity: 0.29,
            rim: 0.55,
            bevel: 16.,
            frost: 0.35,
            refraction: 0.84,
            fallback: Color::Panel,
            ..LiquidGlass::default()
        };
        column().size_full().background(BACKGROUND).clip(true).show(ui, |ui| {
            let _ = shader(&ATMOSPHERE).absolute(0., 0.).size(width, height).show(ui);
            row().size_full().padding_right(16.).padding_left(if sidebar_visible { 0. } else { 16. })
                .gap(SIDEBAR_GUTTER).show(ui, |ui| {
                    if sidebar_visible {
                        component_view(|ui| self.sidebar(ui, glass, sidebar_width)).show(ui);
                    }
                    column().width(0.).grow(1.).height_full().padding_top(12.).padding_bottom(8.)
                        .gap(12.).show(ui, |ui| {
                            component_view(|ui| {
                                self.toolbar(ui, glass, sidebar_available, sidebar_visible)
                            }).show(ui);
                            scroll().key(self.view).height(0.).grow(1.).width_full().padding_right(8.)
                                .padding_bottom(12.).gap(12.).show(ui, |ui| {
                                    if self.view >= 4 {
                                        component_view(|ui| self.sessions(ui)).show(ui);
                                    } else {
                                        component_view(|ui| {
                                            machine(ui, sample.host, self.paused, compact)
                                        }).show(ui);
                                        component_view(|ui| {
                                            self.dashboard(ui, &sample, compact)
                                        }).show(ui);
                                    }
                                });
                        });
                });
            if sidebar_available {
                component_view(|ui| self.sidebar_toggle(ui, glass, sidebar_width)).show(ui);
            }
        });
    }
}

impl Monitor {
    #[component]
    #[rustfmt::skip]
    fn sidebar(&mut self, ui: &mut Ui<'_>, glass: LiquidGlass, width: f32) {
        let rail = LiquidGlass {
            tint: Color::Literal(0x1b1f2b),
            tint_opacity: 0.86,
            bevel: 7.,
            rim: 0.3,
            fallback: Color::Literal(0x1b1f2b),
            ..glass
        };
        column().width(width).height_full().shrink(0.).padding_x(6.).padding_y(9.).gap(6.).show(ui, |ui| {
            let _ = glass_surface(ui, rail, 0., 1.);
            row().height(22.).gap(8.).padding_x(5.).align(Align::Center).show(ui, |ui| {
                svg(&icons::RADIO).size(15., 15.).color(TRANSMIT).show(ui);
                text("Signal Desk").font_size(12.).weight(690).show(ui);
            });
            column().width_full().gap(1.).show(ui, |ui| {
                if nav_item("Home", &icons::HOUSE, self.view == 5).show(ui) {
                    self.view = 5;
                }
                if nav_item("Dashboard", &icons::LAYOUT_GRID, self.view == 0).show(ui) {
                    self.view = 0;
                }
            });
            column().width_full().gap(1.).show(ui, |ui| {
                pane_heading(ui, "Manage");
                if nav_item("Servers", &icons::SERVER, self.view == 4).show(ui) {
                    self.view = 4;
                }
                for (id, (label, icon_asset)) in VIEWS.into_iter().enumerate().skip(1) {
                    ui.keyed(id, |ui| {
                        if nav_item(label, icon_asset, self.view == id).show(ui) {
                            self.view = id;
                        }
                    });
                }
            });
            column().width_full().gap(1.).show(ui, |ui| {
                pane_heading(ui, "Sessions");
                for (id, host) in telemetry::HOSTS.iter().enumerate() {
                    ui.keyed(id, |ui| {
                        if nav_item(host.name, &icons::MONITOR, self.host == id).show(ui) {
                            self.host = id;
                            self.view = 0;
                        }
                    });
                }
            });
            spacer().show(ui);
            self.preferences(ui, glass, false);
        });
    }

    #[rustfmt::skip]
    fn sidebar_toggle(&mut self, ui: &mut Ui<'_>, glass: LiquidGlass, width: f32) {
        let (x, y, icon_asset, label) = if self.sidebar_hidden {
            (16., 24., &icons::PANEL_LEFT_OPEN, "Show sidebar")
        } else {
            (width - 32., 8., &icons::PANEL_LEFT_CLOSE, "Hide sidebar")
        };
        let diameter = 24.;
        let radius = diameter / 2.;
        let material = LiquidGlass {
            bevel: 4.,
            refraction: 0.24,
            rim: 0.2,
            ..glass
        };
        column().absolute(x, y).width(diameter).height(diameter).radius(radius).corner_smoothing(0.).clip(true)
            .material(material).show(ui, |ui| {
                if button("").icon(icon_asset).icon_size(14.).aria_label(label).ghost().width(diameter)
                    .min_width(diameter).height(diameter).min_height(diameter).padding(0.).radius(radius)
                    .corner_smoothing(0.).show(ui).clicked()
                {
                    self.sidebar_hidden = !self.sidebar_hidden;
                }
            });
    }

    #[rustfmt::skip]
    fn toolbar(
        &mut self,
        ui: &mut Ui<'_>,
        glass: LiquidGlass,
        sidebar_available: bool,
        sidebar_visible: bool,
    ) {
        let glass = LiquidGlass {
            tint: TOOLBAR_FACE,
            tint_opacity: 0.65,
            saturation: 0.65,
            frost: 0.5,
            bevel: 5.,
            refraction: 0.28,
            rim: 0.18,
            fallback: TOOLBAR_FACE,
            ..glass
        };
        row().width_full().height(49.).shrink(0.).gap(8.).align(Align::Center)
            .justify(Justify::SpaceBetween).show(ui, |ui| {
                if !sidebar_available {
                    if button(telemetry::HOSTS[self.host].name).icon(&icons::SERVER).icon_size(14.).material(glass)
                        .height(TOOLBAR_HEIGHT).padding_x(12.).font_size(12.).weight(600).radius(TOOLBAR_HEIGHT / 2.)
                        .show(ui).clicked()
                    {
                        self.host ^= 1;
                    }
                } else {
                    row().gap(7.).align(Align::Center)
                        .padding_left(if sidebar_visible { 0. } else { 34. }).show(ui, |ui| {
                            svg(&icons::MONITOR).size(15., 15.).color(Color::Muted).show(ui);
                            text("Sessions").font_size(12.).color(Color::Muted).show(ui);
                            text("/").font_size(12.).color(Color::Muted).show(ui);
                            text(telemetry::HOSTS[self.host].name).font_size(12.).weight(650).show(ui);
                        });
                }
                row().height(TOOLBAR_HEIGHT).padding(SEGMENT_INSET).gap(SEGMENT_GAP).align(Align::Center)
                    .radius(TOOLBAR_HEIGHT / 2.).show(ui, |ui| {
                        let _ = glass_surface(ui, glass, TOOLBAR_HEIGHT / 2., 0.);
                        toolbar_motion::indicator(ui, self.view, VIEWS.len());
                        for (index, (label, _)) in VIEWS.into_iter().enumerate() {
                            let selected = self.view == index;
                            let mut item = button_base(label).key(index).width(SEGMENT_WIDTH).height(SEGMENT_HEIGHT)
                                .radius(SEGMENT_HEIGHT / 2.).align(Align::Center).justify(Justify::Center)
                                .selected(selected);
                            if !selected {
                                item = item.hover_background(SEGMENT_HOVERED).pressed_background(SEGMENT_SELECTED);
                            }
                            if item.show_children(ui, |ui| {
                                text(label).font_size(12.)
                                    .color(if selected { Color::Foreground } else { Color::Literal(0xc0c6ce) })
                                    .show(ui);
                            }).clicked()
                            {
                                self.view = index;
                                ui.request_rebuild();
                            }
                        }
                    });
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    let label = if self.paused { "Resume" } else { "Pause" };
                    let icon_asset = if self.paused { &icons::PLAY } else { &icons::PAUSE };
                    if button(label).icon(icon_asset).icon_size(13.).ghost().height(TOOLBAR_HEIGHT).padding_x(11.)
                        .font_size(12.).radius(TOOLBAR_HEIGHT / 2.).material(glass).show(ui).clicked()
                    {
                        self.paused = !self.paused;
                    }
                    if !sidebar_visible {
                        self.preferences(ui, glass, true);
                    }
                });
            });
    }

    #[component]
    #[rustfmt::skip]
    fn preferences(&mut self, ui: &mut Ui<'_>, glass: LiquidGlass, compact: bool) {
        let label = if compact { "Display settings" } else { "Settings" };
        let trigger = button(if compact { "" } else { label }).icon(&icons::SETTINGS_2).icon_size(14.).aria_label(label)
            .ghost().height(28.).padding_x(8.).font_size(12.);
        let (opaque, paused) = (&mut self.opaque, &mut self.paused);
        let placement = if compact {
            [AttachmentPoint::BottomEnd, AttachmentPoint::TopEnd]
        } else {
            [AttachmentPoint::TopEnd, AttachmentPoint::BottomStart]
        };
        anchored_popover(label, &mut self.settings_open).trigger(trigger).width(292.)
            .attachment(placement[0], placement[1]).motion(Motion::Smooth).material(LiquidGlass {
            fallback: Color::Literal(0x222936),
            tint_opacity: 0.,
            ..glass
        }).show(ui, |ui| {
            column().width_full().gap(10.).show(ui, |ui| {
                text("Display settings").font_size(16.).weight(650).show(ui);
                divider().show(ui);
                preference("Opaque surfaces", "Use solid panels", opaque).show(ui);
                preference("Pause sample playback", "Freeze the live charts", paused).show(ui);
            });
        });
    }

    #[component]
    #[rustfmt::skip]
    fn sessions(&mut self, ui: &mut Ui<'_>) {
        text(if self.view == 4 { "Servers" } else { "Sessions" }).font_size(28.).weight(740).show(ui);
        card().show(ui, |ui| {
            for (index, host) in telemetry::HOSTS.iter().enumerate() {
                ui.keyed(index, |ui| {
                    if nav_item(host.name, &icons::SERVER, index == self.host).show(ui) {
                        self.host = index;
                        self.view = 0;
                    }
                    text(host.hostname).font_size(11.).color(Color::Muted).show(ui);
                });
            }
        });
    }

    #[rustfmt::skip]
    fn dashboard(&mut self, ui: &mut Ui<'_>, sample: &Sample, compact: bool) {
        match self.view {
            1 => {
                load(ui, sample);
                processor(ui, sample);
                memory(ui, sample, &mut self.swap);
            }
            2 => {
                traffic_pair(ui, sample);
                network(ui, sample, &mut self.active_only);
            }
            3 => disks(ui, sample.host.storage),
            _ if compact => {
                load(ui, sample);
                processor(ui, sample);
                memory(ui, sample, &mut self.swap);
                traffic_pair(ui, sample);
                network(ui, sample, &mut self.active_only);
                disks(ui, sample.host.storage);
            }
            _ => {
                row().width_full().gap(GAP).align(Align::Start).show(ui, |ui| {
                    column().width(0.).grow(1.).gap(GAP).show(ui, |ui| {
                        load(ui, sample);
                        processor(ui, sample);
                        memory(ui, sample, &mut self.swap);
                        disks(ui, sample.host.storage);
                    });
                    column().width(0.).grow(1.).gap(GAP).show(ui, |ui| {
                        traffic_pair(ui, sample);
                        network(ui, sample, &mut self.active_only);
                    });
                });
            }
        }
    }
}

#[rustfmt::skip]
fn preference<'a>(label: &'a str, description: &'a str, checked: &'a mut bool) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        row().width_full().align(Align::Center).gap(8.).show(ui, |ui| {
            column().width(0.).min_width(0.).grow(1.).gap(2.).show(ui, |ui| {
                text(label).font_size(13.).weight(600).semantic_hidden().show(ui);
                text(description).font_size(12.).color(Color::Muted).show(ui);
            });
            if switch(label, checked).indicator_only().show(ui).changed() {
                ui.request_rebuild();
            }
        });
    })
}

#[rustfmt::skip]
fn nav_item<'a>(label: &'a str, icon_asset: &'a SvgAsset, selected: bool) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let mut item = button_base(label).width_full().height(27.).radius(6.).selected(selected).padding_x(7.).gap(7.)
            .align(Align::Center).hover_background(Color::ControlHover);
        if selected {
            item = item.background(Color::Literal(0x34394a));
        }
        item.show_children(ui, |ui| {
            svg(icon_asset).size(14., 14.).color(TRANSMIT).show(ui);
            text(label).font_size(12.).weight(if selected { 650 } else { 450 }).show(ui);
        }).clicked()
    })
}

#[rustfmt::skip]
fn pane_heading(ui: &mut Ui<'_>, label: &str) {
    row().height(18.).padding_x(6.).align(Align::End).show(ui, |ui| {
        text(label).font_size(10.).weight(620).color(Color::Muted).show(ui);
    });
}

#[rustfmt::skip]
fn section_label(ui: &mut Ui<'_>, label: &str) {
    text(label).font_size(10.).weight(650).color(Color::Muted).show(ui);
}

#[rustfmt::skip]
fn machine(ui: &mut Ui<'_>, host: &Host, paused: bool, compact: bool) {
    column().width_full().padding_x(2.).gap(12.).shrink(0.).show(ui, |ui| {
        row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            text(host.name).font_size(28.).weight(740).show(ui);
            row().gap(6.).align(Align::Center).padding_x(10.).height(26.).radius(13.)
                .background(Color::Control).show(ui, |ui| {
                    box_().width(6.).height(6.).radius(3.)
                        .background(if paused { Color::Muted } else { ACCENT }).show(ui);
                    text(if paused { "Demo paused" } else { "Demo data" }).font_size(11.).weight(600).show(ui);
                });
        });
        row().width_full().gap(12.).wrap(compact).show(ui, |ui| {
            for (index, (key, value)) in [
                ("HOSTNAME", host.hostname),
                ("OS", host.os),
                ("UPTIME", host.uptime),
                ("ADDRESS", host.address),
            ].into_iter().enumerate()
            {
                column().key(index).width(118.).grow(1.).gap(3.).show(ui, |ui| {
                    section_label(ui, key);
                    text(value).font_size(12.).weight(580).ellipsis(true).show(ui);
                });
            }
        });
    });
}

fn card() -> plico_tree::widgets::Flex {
    column()
        .width_full()
        .shrink(0.)
        .padding(13.)
        .gap(9.)
        .radius(RADIUS)
        .background(CARD)
        .border(1., Color::Border)
}

#[rustfmt::skip]
fn heading(ui: &mut Ui<'_>, label: &str, icon_asset: &SvgAsset) {
    row().gap(7.).align(Align::Center).show(ui, |ui| {
        svg(icon_asset).size(13., 13.).color(Color::Muted).show(ui);
        text(label).font_size(12.).weight(650).show(ui);
    });
}

#[rustfmt::skip]
fn readout(ui: &mut Ui<'_>, value: &str, unit: &str) {
    row().gap(5.).align(Align::Baseline).show(ui, |ui| {
        text(value).font_size(27.).weight(740).show(ui);
        text(unit).font_size(11.).weight(550).color(Color::Muted).show(ui);
    });
}

#[rustfmt::skip]
fn meter(ui: &mut Ui<'_>, portions: &[(f32, Color)]) {
    row().height(7.).width_full().radius(3.5).clip(true).background(TRACK).gap(2.).show(ui, |ui| {
        for (index, &(part, color)) in portions.iter().enumerate() {
            if part > 0. {
                box_().key(index).width_percent(part.clamp(0., 100.)).height_full().radius(3.5).background(color)
                    .show(ui);
            }
        }
    });
}

#[rustfmt::skip]
fn facts(ui: &mut Ui<'_>, entries: &[(&str, String, Color)]) {
    row().gap(8.).width_full().show(ui, |ui| {
        for (index, (label, value, color)) in entries.iter().enumerate() {
            column().key(index).width(0.).grow(1.).gap(3.).show(ui, |ui| {
                row().gap(5.).align(Align::Center).show(ui, |ui| {
                    box_().width(5.).height(5.).radius(2.).background(*color).show(ui);
                    text(*label).font_size(10.).color(Color::Muted).ellipsis(true).show(ui);
                });
                text(value.as_str()).font_size(12.).weight(620).ellipsis(true).show(ui);
            });
        }
    });
}

#[rustfmt::skip]
fn load(ui: &mut Ui<'_>, sample: &Sample) {
    card().show(ui, |ui| {
        heading(ui, "Load average", &icons::ACTIVITY);
        readout(ui, &format!("{:.2}", sample.load), "1 min");
        facts(
            ui,
            &[
                ("5 MIN", format!("{:.2}", sample.load * 1.13), ACCENT),
                ("15 MIN", format!("{:.2}", sample.load * 1.25), RECEIVE),
                ("PROCESSES", format!("{} / 518", sample.running), TRANSMIT),
            ],
        );
    });
}

#[rustfmt::skip]
fn processor(ui: &mut Ui<'_>, sample: &Sample) {
    let total = sample.cpu_user + sample.cpu_system;
    card().show(ui, |ui| {
        heading(ui, "Processor", &icons::CPU);
        readout(ui, &format!("{total:.1}"), "%");
        meter(ui, &[(sample.cpu_user, ACCENT), (sample.cpu_system, RECEIVE)]);
        facts(
            ui,
            &[
                ("USER", format!("{:.1}%", sample.cpu_user), ACCENT),
                ("SYSTEM", format!("{:.1}%", sample.cpu_system), RECEIVE),
                ("WAIT", "0.0%".into(), TRANSMIT),
                ("IDLE", format!("{:.1}%", 100. - total), TRACK),
            ],
        );
    });
}

#[rustfmt::skip]
fn memory(ui: &mut Ui<'_>, sample: &Sample, swap: &mut bool) {
    let (used, cache, capacity) = if *swap { (sample.swap, 0., 4.) } else { (sample.memory, 1.8, sample.host.memory) };
    let pc = used / capacity * 100.;
    card().show(ui, |ui| {
        row().width_full().align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            heading(ui, if *swap { "Swap memory" } else { "Memory" }, &icons::MEMORY_STICK);
            let mut index = usize::from(*swap);
            if segmented(&mut index, &["RAM", "Swap"]).show(ui) {
                *swap = index == 1;
            }
        });
        readout(ui, &format!("{pc:.1}"), "%");
        meter(ui, &[(pc, TRANSMIT), (cache / capacity * 100., RECEIVE)]);
        facts(
            ui,
            &[
                ("USED", format!("{used:.1} GB"), TRANSMIT),
                ("CACHE", format!("{cache:.1} GB"), RECEIVE),
                (
                    "AVAILABLE",
                    format!("{:.1} GB", capacity - used - cache),
                    ACCENT,
                ),
            ],
        );
    });
}

#[rustfmt::skip]
fn disks(ui: &mut Ui<'_>, storage: &[Storage]) {
    card().show(ui, |ui| {
        heading(ui, "Volumes", &icons::HARD_DRIVE);
        for (index, disk) in storage.iter().enumerate() {
            column().key(index).width_full().gap(4.).show(ui, |ui| {
                row().width_full().gap(8.).align(Align::Baseline).show(ui, |ui| {
                    text(disk.name).font_size(11.).weight(580).grow(1.).ellipsis(true).show(ui);
                    text(disk.capacity).font_size(10.).color(Color::Muted).show(ui);
                    fmt!("{:.0}%", disk.used).font_size(11.).weight(620).show(ui);
                });
                meter(ui, &[(disk.used, TRANSMIT)]);
            });
        }
    });
}

#[component]
#[rustfmt::skip]
fn traffic_pair(ui: &mut Ui<'_>, sample: &Sample) {
    row().width_full().gap(GAP).align(Align::Start).show(ui, |ui| {
        traffic("Receive", &icons::ARROW_DOWN, &sample.receive, RECEIVE, "#73c9ff").show(ui);
        traffic("Transmit", &icons::ARROW_UP, &sample.transmit, TRANSMIT, "#b5a0fa").show(ui);
    });
}

#[rustfmt::skip]
fn traffic<'a>(
    label: &'a str,
    icon_asset: &'a SvgAsset,
    samples: &'a [f32],
    color: Color,
    stroke: &'a str,
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        column().width(0.).grow(1.).shrink(0.).padding(12.).gap(6.).radius(RADIUS).background(CARD)
            .border(1., Color::Border).show(ui, |ui| {
                row().gap(5.).align(Align::Center).show(ui, |ui| {
                    svg(icon_asset).size(13., 13.).color(color).show(ui);
                    text(label).font_size(12.).weight(650).show(ui);
                });
                readout(ui, &format!("{:.1}", samples.last().copied().unwrap_or(0.)), "KB/s");
                svg_source(traffic_path(samples, stroke)).size(240., 57.).width_full().show(ui);
                text("LAST 60 SECONDS").font_size(9.).weight(600).color(Color::Muted).show(ui);
            });
    })
}

#[rustfmt::skip]
fn network(ui: &mut Ui<'_>, sample: &Sample, active_only: &mut bool) {
    card().show(ui, |ui| {
        row().width_full().align(Align::Center).justify(Justify::SpaceBetween).gap(6.).show(ui, |ui| {
            heading(ui, "Network interfaces", &icons::NETWORK);
            if button(if *active_only { "Show all" } else { "Active only" }).ghost().height(31.).font_size(11.)
                .show(ui).clicked()
            {
                *active_only = !*active_only;
            }
        });
        for (index, &(name, received, transmitted)) in sample.host.interfaces.iter().enumerate() {
            let (received, transmitted) = if index == 0 {
                (sample.receive[59], sample.transmit[59])
            } else {
                (received, transmitted)
            };
            if *active_only && received == 0. && transmitted == 0. {
                continue;
            }
            column().key(index).width_full().padding_y(4.).gap(4.).show(ui, |ui| {
                row().width_full().gap(8.).align(Align::Center).show(ui, |ui| {
                    text(name).font_size(11.).weight(620).grow(1.).show(ui);
                    fmt!("↓ {received:.1}").font_size(11.)
                        .color(if received > 0. { RECEIVE } else { Color::Muted }).show(ui);
                    fmt!("↑ {transmitted:.1} KB/s").font_size(11.)
                        .color(if transmitted > 0. { TRANSMIT } else { Color::Muted }).show(ui);
                });
                meter(ui, &[(received * 0.72, RECEIVE), (transmitted * 0.72, TRANSMIT)]);
            });
        }
    });
}

fn main() -> Result<(), Error> {
    let options = Options::parse();
    if let Some(path) = options.capture {
        return PreviewScenario::<()> {
            viewport: PreviewViewport {
                width: options.capture_width.unwrap_or(DEFAULT_WINDOW.0),
                height: options.capture_height.unwrap_or(DEFAULT_WINDOW.1),
                scale: 1.,
            },
            ..Default::default()
        }
        .render_tree(|()| Monitor::default())
        .context(RenderSnafu)?
        .write_png(path)
        .context(CaptureSnafu);
    }

    plico_desktop::run_tree_with_services(
        Monitor::with_seed(RandomState::new().hash_one("signal-desk")),
        WindowOptions::new()
            .title("Signal Desk")
            .initial_inner_size(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1)
            .min_inner_size(760, 560),
        plico_desktop::DesktopServices::interactive(),
    )
    .context(WindowSnafu)
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_tree::{Size, TreeTester};

    #[test]
    fn sidebar_can_be_hidden_and_reopened_from_the_work_area() {
        let mut driver = TreeTester::with_viewport(Monitor::default(), Size::new(1280., 720.));
        let shown = driver.find("Dashboard").unwrap();
        let assert_circle = |driver: &TreeTester<Monitor>, label| {
            let [x0, y0, x1, y1] = driver.find(label).unwrap().bounds;
            assert_eq!([x1 - x0, y1 - y0], [24., 24.]);
        };
        assert_circle(&driver, "Hide sidebar");
        driver.click("Hide sidebar");
        assert!(driver.view().sidebar_hidden);
        assert!(driver.find("Dashboard").is_none());
        assert!(driver.find("Display settings").is_some());
        assert_circle(&driver, "Show sidebar");
        driver.click("Show sidebar");
        assert!(!driver.view().sidebar_hidden);
        assert!(driver.find("Dashboard").is_some());
        assert_eq!(driver.view().host, 0);
        assert_eq!(driver.find("Dashboard").unwrap().bounds, shown.bounds);
    }

    #[test]
    fn monitor_switches_sessions_filters_interfaces_and_pauses() {
        let mut driver = TreeTester::with_viewport(
            Monitor::default(),
            Size::new(DEFAULT_WINDOW.0 as f32, DEFAULT_WINDOW.1 as f32),
        );
        let dashboard = driver.find("Dashboard").unwrap();
        let home = driver.find("Home").unwrap();
        assert_ne!(dashboard.id, home.id);
        let [left, top, right, bottom] = dashboard.bounds;
        assert!((right - left - 136.).abs() < 1.);
        assert!((bottom - top - 27.).abs() < 1.);
        assert!(driver.has_text("studio-m2.local"));
        driver.click("Edge Node 01");
        assert!(driver.has_text("edge-01.lab"));
        driver.click("Home");
        assert_eq!(driver.view().view, 5);
        driver.click("Servers");
        assert_eq!(driver.view().view, 4);
        driver.click("Dashboard");
        assert_eq!(driver.view().view, 0);
        assert_eq!(driver.find("Dashboard").unwrap().id, dashboard.id);
        assert_eq!(driver.find("Home").unwrap().id, home.id);
        let receive = driver.find("Receive").unwrap();
        let transmit = driver.find("Transmit").unwrap();
        assert_ne!(receive.id, transmit.id);
        driver.advance(Duration::from_secs(1));
        assert_eq!(driver.find("Receive").unwrap().id, receive.id);
        assert_eq!(driver.find("Transmit").unwrap().id, transmit.id);
        driver.click("Swap");
        assert!(driver.view().swap);
        driver.click("RAM");
        assert!(!driver.view().swap);

        driver.click("Active only");
        assert!(!driver.has_text("docker0"));
        driver.click("Show all");
        assert!(driver.has_text("docker0"));

        driver.advance(Duration::from_secs(1));
        let sample = driver.view().sample;
        let traffic = |monitor: &Monitor| {
            Sample::new(monitor.host, monitor.sample, &monitor.traffic[monitor.host]).receive
        };
        let before_pause = traffic(driver.view());
        assert!(sample > 0);
        driver.click("Pause");
        driver.advance(Duration::from_secs(3));
        assert_eq!(driver.view().sample, sample);
        assert_eq!(traffic(driver.view()), before_pause);
        driver.click("Resume");
        driver.advance(Duration::from_secs(1));
        assert!(driver.view().sample > sample);
        assert_ne!(traffic(driver.view()), before_pause);
    }

    #[plico_test::gpu]
    fn glass_preferences_render_during_opening_and_opaque_switching() {
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scenarios/preferences.json");
        let scenario = PreviewScenario::<()>::load(script).unwrap();
        let mut frames = 0;
        scenario
            .record_tree_frames(
                20,
                |()| Monitor::default(),
                |_, frame| {
                    assert_eq!((frame.width(), frame.height()), (760, 560));
                    frames += 1;
                    Ok(())
                },
            )
            .unwrap();
        assert!(frames > 15);
    }

    #[test]
    fn compact_toolbar_and_display_preferences_work() {
        let mut driver = TreeTester::with_viewport(Monitor::default(), Size::new(760., 560.));
        driver.click("Network");
        assert!(driver.has_text("Network interfaces"));
        assert!(!driver.has_text("Processor"));
        driver.click("Display settings");
        assert!(driver.view().settings_open);
        assert!(driver.semantics().modal_root.is_none());
        assert!(driver.has_text("Use solid panels"));
        driver.click("Opaque surfaces");
        assert!(driver.view().opaque);
        driver.click("Opaque surfaces");
        assert!(!driver.view().opaque);
        assert!(driver.view().settings_open);
        driver.press_key("Escape");
        assert!(!driver.view().settings_open);
        driver.click("Storage");
        assert!(driver.has_text("Volumes"));
        assert!(!driver.has_text("Network interfaces"));
    }
}
