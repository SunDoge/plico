//! A routed desktop workspace running on `plico-tree` and `wgpu`.
mod animation;
mod color_icons;
#[allow(unused_imports)]
mod icons;
use animation::{Animations, SIDEBAR_COMPACT, SIDEBAR_EXPANDED};
use plico::{Router, Track};
use plico_tree::prelude::*;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, plico::Route)]
pub enum Page {
    #[default]
    #[route(icon = color_icons::HOME)]
    Overview,
    #[route(icon = color_icons::CHART_MULTIPLE)]
    Activity,
    #[route(icon = color_icons::SETTINGS)]
    Preferences,
}

#[derive(plico::Defaults)]
pub struct ImmediateSettings {
    pub router: Router<Page>,
    pub dark: bool,
    pub advanced: bool,
    #[initial(true)]
    pub notifications: bool,
    #[initial("Plico workspace".to_owned())]
    pub name: String,
    pub saved: String,
    pub saves: usize,
    pub compact: bool,
    pub inspector: bool,
    pub reduced_motion: bool,
    #[initial(1)]
    pub selected_project: u64,
    pub reverse_order: bool,
    animations: Animations,
}

/// The settings example follows the single immediate application path.
pub type Settings = ImmediateSettings;

/// One sidebar navigation entry. The accessible name is always the route
/// label; the visible label crossfades with `expand`, leaving an icon-only
/// control that stays usable (and still announced) at compact width.
#[rustfmt::skip]
fn nav_entry(ui: &mut Ui<'_>, router: &mut Router<Page>, page: Page, expand: f32) {
    let selected = router.current() == page;
    let m = ui.theme().metrics;
    if button_base(page.label()).key(page.id()).width_full().padding_x(f32::from(m.space(2)))
        .padding_y(f32::from(m.space(1))).height(f32::from(m.control_height) + 4.).radius(f32::from(m.radius))
        .background(if selected { Color::Selection } else { Color::Panel }).hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed).selected(selected).gap(f32::from(m.spacing))
        .align(Align::Center).show_children(ui, |ui| {
            if let Some(asset) = page.icon() {
                svg(asset).square(16.).show(ui);
            }
            text(page.label()).weight(if selected { 600 } else { 400 }).font_size(f32::from(m.font_size)).ellipsis(true)
                .opacity(expand).color(if selected { Color::Accent } else { Color::Muted }).show(ui);
        }).clicked()
    {
        router.go(page);
    }
}

impl ImmediateSettings {
    pub fn go(&mut self, page: Page) {
        self.router.go(page);
    }
    plico::field_getters! {
        (&self);
        current_page: Page => self.router.current(),
        progress: f32 => self.animations.progress(),
        sidebar_width: f32 => self.animations.sidebar(),
        inspector_width: f32 => self.animations.inspector(),
        animation_active: bool => self.animations.active(),
    }
}

impl TreeView for ImmediateSettings {
    fn theme(&self) -> Theme {
        Theme::from_dark(self.dark)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.animations.advance(ui.now());
        self.animations.set_reduced(self.reduced_motion || ui.reduced_motion());
        if self.router.current() != Page::Overview {
            self.animations.cancel();
        }
        let narrow = ui.viewport_width() < 760.;
        self.animations.targets(
            self.compact || narrow,
            self.inspector
                && self.router.current() == Page::Overview
                && ui.viewport_width() >= 1000.,
        );
        row().size_full().align(Align::Stretch).background(Color::Surface).show(ui, |ui| {
            self.show_sidebar(ui);
            column().flex_width().min_width(0.).height_full().padding(20.).gap(18.).show(ui, |ui| {
                control_row(10.).width_full().wrap(true).show(ui, |ui| {
                    text("PLICO / WORKSPACE").font_size(12.).color(Color::Muted).grow(1.).show(ui);
                    button("").icon(&icons::ARROW_LEFT).aria_label("Back").disabled(!self.router.can_back())
                        .on_click(|| { self.router.back(); }).show(ui);
                    button("").icon(&icons::ARROW_RIGHT).aria_label("Forward").disabled(!self.router.can_forward())
                        .on_click(|| { self.router.forward(); }).show(ui);
                    checkbox("Dark theme", &mut self.dark).show(ui);
                });
                control_row(12.).width_full().wrap(true).show(ui, |ui| {
                    column().flex_width().min_width(120.).gap(6.).show(ui, |ui| {
                        text(self.router.current().label()).font_size(28.).weight(700).show(ui);
                        text(match self.router.current() {
                            Page::Overview => "A native workspace. Flex, Grid and retained controls working together.",
                            Page::Activity => "A keyed list, a fixed header and a native scroll viewport.",
                            Page::Preferences => "Application state survives navigation. The editor remains a native control.",
                        }).font_size(13.).color(Color::Muted).show(ui);
                    });
                    if self.router.current() == Page::Overview
                        && button("Details").icon(&icons::PANEL_RIGHT).show(ui).clicked()
                    {
                        self.inspector = !self.inspector;
                    }
                });
                match self.router.current() {
                    Page::Overview => self.show_overview(ui),
                    Page::Activity => self.show_activity(ui),
                    Page::Preferences => {
                        scroll().width_full().flex_height().gap(18.).show(ui, |ui| {
                            self.show_preferences(ui);
                        });
                    }
                }
                row().width_full().gap(8.).show(ui, |ui| {
                    text("Shared Plico view · Taffy geometry").font_size(12.).color(Color::Muted).grow(1.).show(ui);
                    text(if self.animations.active() { "Animating" } else { "Idle · event driven" }).font_size(12.)
                        .color(Color::Muted).show(ui);
                });
            });
        });
        ui.request_animation_frame_if(self.animations.active());
    }
}

impl ImmediateSettings {
    #[rustfmt::skip]
    fn show_sidebar(&mut self, ui: &mut Ui<'_>) {
        let width = self.animations.sidebar();
        let expand = ((f64::from(width) - SIDEBAR_COMPACT) / (SIDEBAR_EXPANDED - SIDEBAR_COMPACT)).clamp(0., 1.) as f32;
        let collapsed = self.compact || ui.viewport_width() < 760.;
        column().size(width, FULL).shrink(0.).padding(12.).gap(18.).clip(true).background(Color::Panel).show(ui, |ui| {
            control_row(8.).height(38.).show(ui, |ui| {
                svg(&color_icons::APPS).square(26.).show(ui);
                text("plico").font_size(23.).weight(700).opacity(expand).ellipsis(true).show(ui);
            });
            column().width_full().gap(8.).show(ui, |ui| {
                for &page in Page::ALL {
                    nav_entry(ui, &mut self.router, page, expand);
                }
            });
            spacer().show(ui);
            let forced_narrow = ui.viewport_width() < 760.;
            button("").icon(if collapsed { &icons::PANEL_LEFT_OPEN } else { &icons::PANEL_LEFT_CLOSE })
                .aria_label("Toggle sidebar").size(FULL, 36.).disabled(forced_narrow)
                .toggle_on_click(&mut self.compact).show(ui);
            text("Backend playground").font_size(12.).color(Color::Muted).ellipsis(true).opacity(expand).show(ui);
        });
    }

    #[rustfmt::skip]
    #[component]
    fn show_overview(&mut self, ui: &mut Ui<'_>) {
        let content = ui.viewport_width() - self.animations.sidebar() - 40.;
        scroll().width_full().flex_height().gap(18.).show(ui, |ui| {
            let tracks = if content >= 660. {
                3
            } else if content >= 400. { 2 } else { 1 };
            grid().width_full().equal_columns(tracks).gap(12.).show(ui, |ui| {
                stat("PROJECTS", "12", Some("4 workspaces active")).show(ui);
                stat("STORAGE", "2.4 GB", Some("Local demo data")).show(ui);
                stat("SYNC HEALTH", "98.6%", Some("Simulated workload")).show(ui);
            });
            row().width_full().gap(16.).align(Align::Stretch).min_height(286.).show(ui, |ui| {
                column().flex_width().min_width(0.).padding(18.).gap(14.).background(Color::Panel)
                    .border(1., Color::Border).radius(8.).show(ui, |ui| {
                        text("Projects").font_size(18.).weight(650).show(ui);
                        text("Select a project; open Details to test the animated split pane.").font_size(13.)
                            .color(Color::Muted).show(ui);
                        for (id, title, note) in [
                            (1u64, "Design system", "Components & typography"),
                            (2, "Desktop client", "Native backend integration"),
                            (3, "Embedded panel", "A smaller rendering target"),
                        ] {
                            control_row(10.).key(id).width_full().padding_y(8.).show(
                                ui,
                                |ui| {
                                    svg(if id == 3 { &color_icons::PUZZLE_PIECE } else { &color_icons::APPS })
                                        .square(20.).show(ui);
                                    column().flex_width().gap(4.).show(ui, |ui| {
                                        text(title).weight(600).show(ui);
                                        text(note).font_size(12.).color(Color::Muted).show(ui);
                                    });
                                    if button(if self.selected_project == id { "Selected" } else { "Open" })
                                        .show(ui).clicked()
                                    {
                                        self.selected_project = id;
                                        self.inspector = true;
                                    }
                                },
                            );
                        }
                    });
                if self.animations.inspector() > 0.
                    || (self.inspector && ui.viewport_width() >= 1000.)
                {
                    column().width(self.animations.inspector()).shrink(0.).clip(true).background(Color::Panel)
                        .radius(8.).show(ui, |ui| {
                            column().width_full().padding(18.).gap(14.).show(ui, |ui| {
                                text("Project details").font_size(18.).weight(650).show(ui);
                                fmt!("Workspace 0{}", self.selected_project).weight(600).show(ui);
                                text("The pane width is sampled from the same injected clock.").font_size(13.)
                                    .color(Color::Muted).show(ui);
                                text("Status").weight(600).show(ui);
                                text("Ready to sync").color(Color::Accent).show(ui);
                                button("Close details").on_click(|| self.inspector = false).show(ui);
                            });
                        });
                }
            });
            panel().show(ui, |ui| {
                control_row(10.).width_full().wrap(true).show(ui, |ui| {
                    text("Sync preview").font_size(18.).weight(650).grow(1.).show(ui);
                    button("Run preview").icon(&icons::PLAY).primary().on_click(|| self.animations.start()).show(ui);
                    button("Stop").icon(&icons::PAUSE).disabled(!self.animations.progress_running())
                        .on_click(|| self.animations.cancel()).show(ui);
                });
                text("A finite, simulated job. No network traffic.").font_size(13.).color(Color::Muted).show(ui);
                progress_bar(ui, self.animations.progress());
                fmt!(
                    "{}% complete",
                    (self.animations.progress() * 100.).round() as u32
                ).font_size(13.).color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn show_activity(&mut self, ui: &mut Ui<'_>) {
        control_row(12.).width_full().show(ui, |ui| {
            text("30 local events").color(Color::Muted).grow(1.).show(ui);
            button("Reverse order").toggle_on_click(&mut self.reverse_order).show(ui);
        });
        let available =
            (ui.viewport_width() - self.animations.sidebar() - 40. - 24. - 24. - 20. - 84.).max(0.);
        let tracks = [
            Track::Px(available * 0.58),
            Track::Px(available * 0.42),
            Track::Px(84.),
        ];
        activity_row(ui, "EVENT", "WORKSPACE", "STATE", true, tracks);
        let reverse = self.reverse_order;
        scroll().width_full().flex_height().gap(4.).show(ui, |ui| {
            for index in 0..30u64 {
                let id = if reverse { 29 - index } else { index };
                ui.keyed(id, |ui| {
                    activity_row(ui, &format!("Sync checkpoint {:02}", id + 1),
                        if id % 2 == 0 { "Desktop client" } else { "Design system" },
                        if id % 5 == 0 { "Queued" } else { "Complete" }, false, tracks);
                });
            }
        });
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn show_preferences(&mut self, ui: &mut Ui<'_>) {
        panel().title("Profile / 工作区").show(ui, |ui| {
            text("Workspace name").show(ui);
            text_input("Workspace name", &mut self.name).placeholder("Enter a name").size(FULL, 36.).show(ui);
            fmt!("Current name: {}", self.name).color(Color::Muted).show(ui);
            checkbox("Enable notifications", &mut self.notifications).show(ui);
            checkbox("Show advanced options", &mut self.advanced).show(ui);
            if self.advanced {
                column().width_full().gap(8.).padding(12.).radius(6.).background(Color::Control).show(ui, |ui| {
                    text("Advanced options").weight(600).show(ui);
                    text("This branch is mounted on demand. Toggle it to test removal and recreation.").show(ui);
                    row().gap(8.).show(ui, |ui| {
                        button("Nested action").disabled(true).show(ui);
                        button("Another action").disabled(true).show(ui);
                    });
                });
            }
        });
        control_row(12.).width_full().wrap(true).show(ui, |ui| {
            checkbox("Dark theme", &mut self.dark).show(ui);
            button("Disabled action").disabled(true).show(ui);
        });
        row().width_full().gap(8.).wrap(true).show(ui, |ui| {
            if button("Save changes").icon(&icons::CHECK).primary().show(ui).clicked() {
                self.saves += 1;
                self.saved = format!("Saved {}: {}", self.saves, self.name);
            }
            button("Reset name").on_click(|| self.name = "Plico workspace".to_owned()).show(ui);
        });
        text(if self.saved.is_empty() { "No changes saved yet" } else { &self.saved }).color(Color::Muted).show(ui);
        checkbox("Reduce motion", &mut self.reduced_motion).show(ui);
    }
}

#[rustfmt::skip]
fn progress_bar(ui: &mut Ui<'_>, value: f32) {
    row().size(FULL, 8.).background(Color::Control).radius(4.).clip(true).child(
        box_().size(percent(value.clamp(0., 1.) * 100.), 8.).background(Color::Accent).radius(4.)).show(ui);
}

#[rustfmt::skip]
fn activity_row(
    ui: &mut Ui<'_>,
    event: &str,
    project: &str,
    state: &str,
    heading: bool,
    tracks: [Track; 3],
) {
    grid().width_full().grid_columns(tracks).gap(12.).padding(12.).shrink(0.)
        .background(if heading { Color::Control } else { Color::Panel }).show(ui, |ui| {
            text(event).font_size(13.).weight(if heading { 600 } else { 400 }).ellipsis(true).show(ui);
            text(project).font_size(13.).color(Color::Muted).ellipsis(true).show(ui);
            text(state).font_size(13.).color(if heading { Color::Muted } else { Color::Accent }).show(ui);
        });
}
