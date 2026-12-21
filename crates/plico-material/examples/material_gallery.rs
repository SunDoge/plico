use plico::icons;
use plico_material::{self as m3, ButtonVariant::*, Card, MaterialTheme, Palette, Type::*};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::prelude::*;

const SEEDS: [(&str, u32); 4] = [
    ("Amber", 0xa76000),
    ("Rose", 0xbc3157),
    ("Violet", 0x6750a4),
    ("Ocean", 0x006a84),
];

struct Gallery {
    colors: MaterialTheme,
    seed: usize,
    dark: bool,
    wifi: bool,
    bluetooth: bool,
    locked: bool,
    emails: bool,
    notifications: bool,
    delivery: usize,
    filters: [bool; 3],
    presses: usize,
}

impl Gallery {
    fn new(dark: bool) -> Self {
        Self {
            colors: MaterialTheme::new(SEEDS[0].1),
            seed: 0,
            dark,
            wifi: true,
            bluetooth: false,
            locked: false,
            emails: true,
            notifications: false,
            delivery: 0,
            filters: [true, false, false],
            presses: 0,
        }
    }

    fn palette(&self) -> Palette {
        self.colors.palette(self.dark)
    }

    #[component]
    fn header(&mut self, ui: &mut Ui, p: Palette) {
        row()
            .width_full()
            .align(Align::Center)
            .gap(10.)
            .wrap(true)
            .show(ui, |ui| {
                TitleMedium
                    .text("Plico  /  Material 3")
                    .color(p.on_surface)
                    .show(ui);
                spacer().show(ui);
                for (i, (name, rgb)) in SEEDS.iter().copied().enumerate() {
                    ui.keyed(name, |ui| {
                        if button_base(name)
                            .size(32., 32.)
                            .radius(16.)
                            .center()
                            .selected(self.seed == i)
                            .background(Color::Literal(rgb))
                            .show_children(ui, |ui| {
                                if self.seed == i {
                                    icon(&icons::CHECK)
                                        .size(18., 18.)
                                        .color(Color::Literal(0xffffff))
                                        .show(ui);
                                }
                            })
                            .clicked()
                        {
                            self.seed = i;
                            self.colors = MaterialTheme::new(rgb);
                            ui.request_rebuild();
                        }
                    });
                }
                m3::switch("Dark", &mut self.dark).show(ui);
            });
    }

    #[component]
    fn actions(&mut self, ui: &mut Ui, p: Palette) {
        Card::Outlined.show(ui, |ui| {
            row().width_full().align(Align::Center).show(ui, |ui| {
                TitleMedium.text("Buttons").color(p.on_surface).show(ui);
                spacer().show(ui);
                LabelLarge
                    .text(format!("{} presses", self.presses))
                    .color(p.primary)
                    .show(ui);
            });
            row().width_full().wrap(true).gap(12.).show(ui, |ui| {
                for (name, variant) in [
                    ("Filled", Filled),
                    ("Tonal", Tonal),
                    ("Outlined", Outlined),
                    ("Elevated", Elevated),
                    ("Text", Text),
                ] {
                    ui.keyed(name, |ui| {
                        if m3::button(name).variant(variant).show(ui).clicked() {
                            self.presses += 1;
                            ui.request_rebuild();
                        }
                    });
                }
                m3::button("Disabled").disabled(true).show(ui);
                if m3::icon_button("Reset count", &icons::X)
                    .variant(Tonal)
                    .square()
                    .show(ui)
                    .clicked()
                {
                    self.presses = 0;
                    ui.request_rebuild();
                }
            });
        });
    }

    #[component]
    fn content(&mut self, ui: &mut Ui, p: Palette) {
        HeadlineLarge
            .text("Actions & selection")
            .weight(650)
            .color(p.on_surface)
            .show(ui);
        self.actions(ui, p);
        Card::Outlined.show(ui, |ui| {
            TitleMedium.text("Switches").color(p.on_surface).show(ui);
            row().width_full().wrap(true).gap(24.).show(ui, |ui| {
                m3::switch("Wi-Fi", &mut self.wifi).show(ui);
                m3::switch("Bluetooth", &mut self.bluetooth).show(ui);
                m3::switch("Disabled", &mut self.locked)
                    .disabled(true)
                    .show(ui);
            });
        });
        grid()
            .width_full()
            .gap(16.)
            .grid_columns([fr(1.), fr(1.)])
            .show(ui, |ui| {
                Card::Elevated.show(ui, |ui| {
                    TitleMedium
                        .text("Notifications")
                        .color(p.on_surface)
                        .show(ui);
                    column().gap(4.).align(Align::Start).show(ui, |ui| {
                        m3::checkbox("Email updates", &mut self.emails).show(ui);
                        m3::checkbox("Push alerts", &mut self.notifications).show(ui);
                    });
                });
                m3::card().show(ui, |ui| {
                    TitleMedium.text("Delivery").color(p.on_surface).show(ui);
                    m3::radio_group(
                        "Delivery",
                        &mut self.delivery,
                        &["Immediately", "Daily digest"],
                    )
                    .show(ui);
                });
            });
        Card::Outlined.show(ui, |ui| {
            TitleMedium
                .text("Filter chips")
                .color(p.on_surface)
                .show(ui);
            row().width_full().wrap(true).gap(8.).show(ui, |ui| {
                for (name, selected) in ["Design", "Engineering", "Research"]
                    .into_iter()
                    .zip(&mut self.filters)
                {
                    ui.keyed(name, |ui| {
                        m3::filter_chip(name, selected).show(ui);
                    });
                }
            });
        });
    }
}

impl TreeView for Gallery {
    fn theme(&self) -> Theme {
        self.palette().theme
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let p = self.palette();
        p.provide(ui, |ui| {
            column()
                .size_full()
                .background(p.surface_container)
                .padding(20.)
                .gap(16.)
                .show(ui, |ui| {
                    self.header(ui, p);
                    scroll()
                        .width_full()
                        .grow(1.)
                        .min_height(0.)
                        .show(ui, |ui| {
                            column()
                                .width_full()
                                .background(p.surface_lowest)
                                .padding(24.)
                                .gap(16.)
                                .radius(28.)
                                .show(ui, |ui| {
                                    self.content(ui, p);
                                });
                        });
                });
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    if let Some(dir) = std::env::var_os("PLICO_MATERIAL_CAPTURE") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut text = TextContext::new();
        for (name, dark, width) in [
            ("light", false, 880),
            ("dark", true, 880),
            ("compact", false, 560),
        ] {
            let mut source = TreeSource::new(Gallery::new(dark));
            let mut scene = Scene::new();
            source.prepare_layout(&mut text, width, 800).unwrap();
            source.paint_scene(&mut scene, &mut text, (width, 800), 1.);
            plico_shell::renderer::render_to_png(
                &scene,
                width,
                800,
                source.base_color(),
                &dir.join(format!("{name}.png")).to_string_lossy(),
            )
            .unwrap();
        }
        return Ok(());
    }
    plico_desktop::DesktopServices::interactive().run_source(
        TreeSource::new(Gallery::new(false)),
        plico_desktop::WindowOptions::new()
            .title("Material 3")
            .initial_inner_size(880, 800)
            .min_inner_size(560, 440),
    )
}
