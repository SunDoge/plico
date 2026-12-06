//! Full interactive Plico Tree (`plico-tree`) component gallery.
//!
//! Run with: `cargo run -p plico-tree --example gallery`

use plico::Track;
use plico_tree::{fmt, prelude::*};

struct Gallery {
    page: usize,
    dark: bool,
    name: String,
    email: String,
    checked: bool,
    switched: bool,
    volume: f64,
    segment: usize,
    tab: usize,
    radio_idx: usize,
    workers: f64,
    chip_a: bool,
    chip_b: bool,
    select_idx: usize,
    tree_src_open: bool,
    general_open: bool,
    privacy_open: bool,
    selected_row: usize,
    modal_open: bool,
    popover_open: bool,
    clicks: u32,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            page: 0,
            dark: true,
            name: "Ada Lovelace".into(),
            email: "ada@plico.dev".into(),
            checked: true,
            switched: true,
            volume: 64.,
            segment: 1,
            tab: 0,
            radio_idx: 0,
            workers: 4.,
            chip_a: true,
            chip_b: false,
            select_idx: 0,
            tree_src_open: true,
            general_open: true,
            privacy_open: false,
            selected_row: 0,
            modal_open: false,
            popover_open: false,
            clicks: 0,
        }
    }
}

const PAGES: [&str; 5] = [
    "Controls",
    "Forms & Layout",
    "Data & Tree",
    "Overlays",
    "Materials",
];

impl TreeView for Gallery {
    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        row().size_full().background(Color::Surface).show(ui, |ui| {
            sidebar(ui, 210., |ui| {
                text("Plico Tree").font_size(20.).weight(750).show(ui);
                text("Owned Builders · Open Tree").font_size(11.).color(Color::Muted).show(ui);
                divider().show(ui);
                for (i, &label) in PAGES.iter().enumerate() {
                    let active = self.page == i;
                    if button_base(label).key(i).selected(active).width_full().padding_x(10.).padding_y(8.).radius(6.)
                        .background(if active { Color::Selection } else { Color::Panel })
                        .hover_background(Color::ControlHover).show_children(ui, |ui| {
                            text(label).font_size(13.).weight(if active { 650 } else { 450 })
                                .color(if active { Color::Accent } else { Color::Foreground }).show(ui);
                        }).clicked()
                    {
                        self.page = i;
                    }
                }
                spacer().show(ui);
                switch("Dark theme", &mut self.dark).show(ui);
            });
            scroll().width(0.).grow(1.).height_full().padding(24.).gap(18.).show(ui, |ui| {
                breadcrumbs(ui, &["Plico", "Gallery", PAGES[self.page]]);
                text(PAGES[self.page]).font_size(26.).weight(750).show(ui);
                match self.page {
                    0 => self.controls_page(ui),
                    1 => self.forms_page(ui),
                    2 => self.data_page(ui),
                    3 => self.overlays_page(ui),
                    _ => self.materials_page(ui),
                }
            });
        });
    }
}

impl Gallery {
    #[rustfmt::skip]
    fn controls_page(&mut self, ui: &mut Ui<'_>) {
        panel(
            ui,
            Some("Buttons & Badges"),
            Some("Zero-lifetime owned builders"),
            |ui| {
                row().gap(10.).align(Align::Center).wrap(true).show(ui, |ui| {
                    if button("Primary").primary().show(ui).clicked() {
                        self.clicks += 1;
                    }
                    if button("Standard").show(ui).clicked() {
                        self.clicks += 1;
                    }
                    button("Ghost").ghost().show(ui);
                    button("Disabled").disabled(true).show(ui);
                    badge(ui, &format!("Clicks: {}", self.clicks), Tone::Neutral);
                    tag(ui, "v2");
                    avatar("Plico Labs").size(30.).show(ui);
                });
                segmented(&mut self.segment, &["Compact", "Standard", "Spacious"]).show(ui);
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    if chip(ui, "Pinned", self.chip_a) {
                        self.chip_a = !self.chip_a;
                    }
                    if chip(ui, "Verified", self.chip_b) {
                        self.chip_b = !self.chip_b;
                    }
                });
            },
        );
        panel(ui, Some("Inputs, Toggles & Sliders"), None, |ui| {
            row().gap(16.).align(Align::Center).wrap(true).show(ui, |ui| {
                checkbox("Remember session", &mut self.checked).show(ui);
                switch("Live updates", &mut self.switched).show(ui);
                stepper(ui, "Workers", &mut self.workers, 1. ..=16., 1.);
            });
            row().gap(12.).show(ui, |ui| {
                if radio(ui, "Balanced", self.radio_idx == 0) {
                    self.radio_idx = 0;
                }
                if radio(ui, "Performance", self.radio_idx == 1) {
                    self.radio_idx = 1;
                }
            });
            slider("Volume", &mut self.volume, 0. ..=100.).width(320.).show(ui);
            progress(ui, "Level", (self.volume / 100.) as f32);
        });
        alert(ui, Tone::Info, "Immediate API, Open Retained Tree",
            "Clean frames run 0 layouts and 0 repaints via persistent WidgetPod caches.");
    }

    #[rustfmt::skip]
    fn forms_page(&mut self, ui: &mut Ui<'_>) {
        grid().width_full().grid_columns([Track::Fr(1.), Track::Fr(1.), Track::Fr(1.)]).gap(12.).show(ui, |ui| {
            stat(ui, "DIFF (1K NODES)", "90 µs", Some("0 heap allocations"));
            stat(ui, "MEMO HIT (10K)", "49 ns", Some("True O(1) subtree skip"));
            stat(ui, "MACROS", "0", Some("#[track_caller] identity"));
        });
        panel(
            ui,
            Some("Single-Pass Form Layout"),
            Some("Shared label column computed in one layout pass"),
            |ui| {
                form().row_gap(10.).show(ui, |ui| {
                    field("Full name").show(ui, |ui| {
                        text_input("Full name", &mut self.name).width(280.).show(ui);
                    });
                    field("Email address").show(ui, |ui| {
                        text_input("Email address", &mut self.email).width(280.).show(ui);
                    });
                    field("Role").show(ui, |ui| {
                        select(
                            "Role",
                            &mut self.select_idx,
                            &[
                                SelectOption::new("maintainer", 0, "Maintainer"),
                                SelectOption::new("reviewer", 1, "Reviewer"),
                                SelectOption::new("contributor", 2, "Contributor"),
                            ],
                        ).show(ui);
                    });
                });
                fmt!("Preview: {} <{}>", self.name, self.email).font_size(12.).color(Color::Muted).show(ui);
            },
        );
        accordion(ui, |ui| {
            collapsible(ui, "General", &mut self.general_open, |ui| {
                text("Shared workspace preferences.").font_size(13.).color(Color::Muted).show(ui);
            });
            collapsible(ui, "Privacy", &mut self.privacy_open, |ui| {
                text("Local-only telemetry and crash reports.").font_size(13.).color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn data_page(&mut self, ui: &mut Ui<'_>) {
        tabs(&mut self.tab, &["Table", "Tree", "Empty & Skeleton"]).show(ui);
        match self.tab {
            0 => {
                let cols = [
                    TableColumn::new("Crate", 1.2),
                    TableColumn::new("Role", 1.5),
                    TableColumn::new("Status", 0.8),
                ];
                column().width_full().radius(8.).clip(true).border(1., Color::Border).show(ui, |ui| {
                    table_header(ui, &cols);
                    for (i, row_data) in [
                        [
                            "plico-tree",
                            "Open retained Widget tree + owned builders",
                            "Ready",
                        ],
                        ["plico-wgpu", "Vello GPU renderer + Liquid Glass", "Ready"],
                        [
                            "plico-desktop",
                            "Window host + PreviewScenario::render_tree",
                            "Ready",
                        ],
                    ].into_iter().enumerate()
                    {
                        if table_row(ui, i, self.selected_row == i, &cols, &row_data) {
                            self.selected_row = i;
                        }
                    }
                });
            }
            1 => {
                panel(ui, Some("Workspace Explorer"), None, |ui| {
                    tree_item(
                        ui,
                        "crates/plico-tree",
                        false,
                        Some(&mut self.tree_src_open),
                        0,
                        |ui| {
                            tree_item(ui, "src/tree.rs", true, None, 1, |_| {});
                            tree_item(ui, "src/ui.rs", false, None, 1, |_| {});
                            tree_item(ui, "src/widgets/kit.rs", false, None, 1, |_| {});
                        },
                    );
                    tree_item(ui, "docs/tree.md", false, None, 0, |_| {});
                });
            }
            _ => {
                empty_state(ui, "No background jobs", "Start a task to view progress here.");
                panel(ui, Some("Loading Skeleton"), None, |ui| {
                    skeleton(ui, 260., 16.);
                    skeleton(ui, 180., 12.);
                });
            }
        }
    }

    #[rustfmt::skip]
    fn overlays_page(&mut self, ui: &mut Ui<'_>) {
        panel(
            ui,
            Some("Portal Modals & Popovers"),
            Some("Escape clip & scroll containers, trap focus, dismiss on Escape"),
            |ui| {
                row().gap(10.).show(ui, |ui| {
                    if button("Open Modal").primary().show(ui).clicked() {
                        self.modal_open = true;
                    }
                    anchored_popover("Open Popover", &mut self.popover_open).width(300.).show(ui, |ui| {
                        column().gap(8.).show(ui, |ui| {
                            text("Quick settings").font_size(15.).weight(650).show(ui);
                            switch("Dark theme", &mut self.dark).show(ui);
                        });
                    });
                });
                toast(ui, Tone::Success, "All 21 widget-kit controls verified.");
            },
        );
        if modal("Confirm Migration", self.modal_open).width(380.).show(ui, |ui| {
            column().gap(12.).show(ui, |ui| {
                text("Portal Modal").font_size(18.).weight(700).show(ui);
                text("Rendered in the top-level overlay pass with Escape dismissal.").font_size(13.)
                    .color(Color::Muted).show(ui);
                row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                    if button("Close").primary().show(ui).clicked() {
                        self.modal_open = false;
                    }
                });
            });
        }).dismissed()
        {
            self.modal_open = false;
        }
    }

    #[rustfmt::skip]
    fn materials_page(&mut self, ui: &mut Ui<'_>) {
        let glass = LiquidGlass {
            enabled: true,
            tint: Color::Literal(0x273952),
            tint_opacity: 0.35,
            rim: 0.55,
            bevel: 14.,
            frost: 0.4,
            refraction: 0.8,
            fallback: Color::Panel,
            ..LiquidGlass::default()
        };
        row().width_full().gap(16.).wrap(true).show(ui, |ui| {
            column().width(280.).padding(20.).gap(10.).radius(18.).material(glass).elevation(Elevation::OVERLAY)
                .show(ui, |ui| {
                    text("Liquid Glass").font_size(18.).weight(700).show(ui);
                    text("Continuous squircle corners (corner_smoothing = 1.0) with layered elevation.").font_size(13.)
                        .color(Color::Muted).show(ui);
                });
            column().width(280.).padding(20.).gap(10.).radius(18.).background(Color::Panel).border(1., Color::Border)
                .elevation(Elevation::PANEL).show(ui, |ui| {
                    text("Elevated Panel").font_size(18.).weight(700).show(ui);
                    text("Gaussian contact + ambient shadow layers.").font_size(13.).color(Color::Muted).show(ui);
                });
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_tree(
        Gallery::default(),
        plico_desktop::WindowOptions::new()
            .title("Plico Tree · Component Gallery")
            .initial_inner_size(1040, 720)
            .min_inner_size(720, 520),
    )
}
