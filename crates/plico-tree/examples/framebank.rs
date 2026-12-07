//! Framebank-class media library proof built on `plico-tree` + `plico-wgpu`.
//!
//! Demonstrates:
//! - Owned builders, full readable style names + `.width_full()` / `.size_full()`
//! - Zero `#[component]` proc-macros, zero borrowing builder lifetimes
//! - Minimal `Ui` cursor (no widget methods on `Ui`)
//! - Single-pass `aspect_fit` detail stage (no manual pixel subtraction!)
//! - Single-pass `form` inspector metadata alignment
//! - Portal `modal` dialog escaping scroll/clip
//! - Real `Bitmap` thumbnails, `scroll()`, `slider()`, `text_input()`, keyboard nav
//!
//! Run: cargo run -p plico-tree --example framebank

use plico::Bitmap;
use plico_renderer::{KeyEvent, KeyPhase};
use plico_tree::prelude::*;

const BG: Color = Color::Literal(0x171613);
const RAIL: Color = Color::Literal(0x1d1c18);
const PANEL: Color = Color::Literal(0x21201c);
const EDGE: Color = Color::Literal(0x35332c);
const INK: Color = Color::Literal(0xf6efe2);
const SUB: Color = Color::Literal(0xb3aa99);
const GOLD: Color = Color::Literal(0xf2c078);
const ACTIVE: Color = Color::Literal(0x3a3022);
const VIEWPORT: Color = Color::Literal(0x100f0e);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Photo,
    Video,
    Favorites,
}

impl Filter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All assets",
            Self::Photo => "Images",
            Self::Video => "Videos",
            Self::Favorites => "Favorites",
        }
    }

    fn matches(self, asset: &Asset) -> bool {
        match self {
            Self::All => true,
            Self::Photo => !asset.is_video,
            Self::Video => asset.is_video,
            Self::Favorites => asset.favorite,
        }
    }
}

struct Asset {
    id: u64,
    title: String,
    collection: &'static str,
    format: &'static str,
    dimensions: (u32, u32),
    is_video: bool,
    favorite: bool,
    preview: Bitmap,
}

fn gradient_bitmap(w: u32, h: u32, r0: u8, g0: u8, b0: u8) -> Bitmap {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w.max(1) as f32;
            let fy = y as f32 / h.max(1) as f32;
            pixels.push((f32::from(r0) * (0.4 + 0.6 * fx)) as u8);
            pixels.push((f32::from(g0) * (0.4 + 0.6 * fy)) as u8);
            pixels.push((f32::from(b0) * (0.5 + 0.5 * (1. - fx))) as u8);
            pixels.push(255);
        }
    }
    Bitmap::from_rgba(w, h, pixels).expect("valid gradient bitmap")
}

struct FramebankApp {
    assets: Vec<Asset>,
    query: String,
    filter: Filter,
    selected: Option<u64>,
    zoom: f64,
    import_modal: bool,
}

impl Default for FramebankApp {
    fn default() -> Self {
        Self {
            assets: vec![
                Asset {
                    id: 1,
                    title: "Morning Ridge".into(),
                    collection: "Field notes",
                    format: "JPEG",
                    dimensions: (1600, 1000),
                    is_video: false,
                    favorite: true,
                    preview: gradient_bitmap(160, 100, 240, 180, 110),
                },
                Asset {
                    id: 2,
                    title: "Harbor Mist".into(),
                    collection: "Form studies",
                    format: "PNG",
                    dimensions: (1280, 720),
                    is_video: false,
                    favorite: false,
                    preview: gradient_bitmap(160, 90, 100, 160, 220),
                },
                Asset {
                    id: 3,
                    title: "Studio Timelapse".into(),
                    collection: "Field notes",
                    format: "MP4",
                    dimensions: (1920, 1080),
                    is_video: true,
                    favorite: false,
                    preview: gradient_bitmap(160, 90, 190, 120, 160),
                },
                Asset {
                    id: 4,
                    title: "Cedar Shadows".into(),
                    collection: "Form studies",
                    format: "WEBP",
                    dimensions: (1200, 1200),
                    is_video: false,
                    favorite: true,
                    preview: gradient_bitmap(120, 120, 130, 190, 140),
                },
            ],
            query: String::new(),
            filter: Filter::All,
            selected: None,
            zoom: 100.,
            import_modal: false,
        }
    }
}

impl FramebankApp {
    fn filtered_ids(&self) -> Vec<u64> {
        let q = self.query.to_lowercase();
        self.assets
            .iter()
            .filter(|a| {
                self.filter.matches(a)
                    && (q.is_empty()
                        || a.title.to_lowercase().contains(&q)
                        || a.collection.to_lowercase().contains(&q))
            })
            .map(|a| a.id)
            .collect()
    }

    #[rustfmt::skip]
    fn header(&mut self, ui: &mut Ui<'_>) {
        row().height(64.).width_full().padding_x(20.).gap(14.).align(Align::Center).shrink(0.).background(RAIL)
            .show(ui, |ui| {
                row().width(170.).gap(10.).align(Align::Center).show(ui, |ui| {
                    box_().size(32., 32.).radius(8.).background(GOLD).show(ui);
                    text("Framebank").font_size(19.).weight(700).color(INK).show(ui);
                });
                text_input("Search assets", &mut self.query).placeholder("Search by title or collection").width(320.)
                    .height(36.).background(BG).border(1., EDGE).radius(8.).show(ui);
                if !self.query.is_empty() && button("Clear").ghost().show(ui).clicked() {
                    self.query.clear();
                }
                spacer().show(ui);
                if button("Import files").primary().height(36.).radius(8.).show(ui).clicked() {
                    self.import_modal = true;
                }
            });
    }

    #[rustfmt::skip]
    fn sidebar(&mut self, ui: &mut Ui<'_>) {
        column().width(196.).height_full().shrink(0.).background(RAIL).padding(16.).gap(6.).show(ui, |ui| {
            text("LIBRARY").font_size(11.).weight(600).color(SUB).show(ui);
            for filter in [Filter::All, Filter::Photo, Filter::Video, Filter::Favorites] {
                let active = self.filter == filter;
                if button_base(filter.label()).key(filter.label()).width_full().height(36.).padding_x(10.)
                    .radius(8.).background(if active { ACTIVE } else { RAIL }).hover_background(PANEL)
                    .show_children(ui, |ui| {
                        text(filter.label()).font_size(13.).color(if active { GOLD } else { INK }).show(ui);
                    }).clicked()
                {
                    self.filter = filter;
                    self.selected = None;
                }
            }
            divider().margin_y(10.).show(ui);
            spacer().show(ui);
            fmt!("{} items in library", self.assets.len()).font_size(12.).color(SUB).show(ui);
        });
    }

    #[rustfmt::skip]
    fn gallery(&mut self, ui: &mut Ui<'_>) {
        let ids = self.filtered_ids();
        let mut open_id = None;
        let mut toggle_fav = None;
        scroll().grow(1.).height_full().padding(24.).gap(16.).show(ui, |ui| {
            column().gap(4.).show(ui, |ui| {
                text(if self.query.is_empty() { self.filter.label() } else { "Search results" }).font_size(28.)
                    .weight(700).color(INK).show(ui);
                fmt!("{} assets", ids.len()).font_size(13.).color(SUB).show(ui);
            });
            if ids.is_empty() {
                column().width_full().height(200.).background(PANEL).border(1., EDGE).radius(10.).center().gap(8.)
                    .show(ui, |ui| {
                        text("No matching assets").font_size(18.).weight(600).color(INK).show(ui);
                        text("Try another search or choose a different filter.").font_size(13.).color(SUB).show(ui);
                    });
            } else {
                grid().width_full().gap(14.).grid_columns([fr(1.), fr(1.)]).show(ui, |ui| {
                    for id in ids {
                        let asset = self.assets.iter().find(|a| a.id == id).unwrap();
                        column().key(id).background(PANEL).border(1., EDGE).radius(10.).padding(12.).gap(8.)
                            .show(ui, |ui| {
                                bitmap(&asset.preview).width_full().height(130.).radius(8.).cover(true)
                                    .show(ui);
                                row().width_full().align(Align::Center).gap(8.).show(
                                    ui,
                                    |ui| {
                                        text(asset.title.as_str()).font_size(14.).weight(600).color(INK)
                                            .grow(1.).show(ui);
                                        if button(if asset.favorite { "★" } else { "☆" }).ghost().show(ui)
                                            .clicked()
                                        {
                                            toggle_fav = Some(id);
                                        }
                                        if button("Open").show(ui).clicked() {
                                            open_id = Some(id);
                                        }
                                    },
                                );
                            });
                    }
                });
            }
        });
        if let Some(id) = toggle_fav
            && let Some(a) = self.assets.iter_mut().find(|a| a.id == id)
        {
            a.favorite = !a.favorite;
        }
        if let Some(id) = open_id {
            self.selected = Some(id);
            self.zoom = 100.;
        }
    }

    #[rustfmt::skip]
    fn detail(&mut self, ui: &mut Ui<'_>, id: u64) {
        let Some(idx) = self.assets.iter().position(|a| a.id == id) else {
            self.selected = None;
            return;
        };
        let mut go_back = false;
        let mut flip_fav = false;
        let title = self.assets[idx].title.clone();
        let format = self.assets[idx].format;
        let collection = self.assets[idx].collection;
        let (w, h) = self.assets[idx].dimensions;
        let favorite = self.assets[idx].favorite;

        column().grow(1.).height_full().padding(18.).gap(12.).show(ui, |ui| {
            row().width_full().height(40.).align(Align::Center).gap(10.).show(ui, |ui| {
                if button("← Library").show(ui).clicked() {
                    go_back = true;
                }
                text(title.as_str()).font_size(18.).weight(700).color(INK).show(ui);
                spacer().show(ui);
                slider("Zoom", &mut self.zoom, 50.0..=200.0).step(25.).width(140.).show(ui);
                fmt!("{:.0}%", self.zoom).font_size(13.).color(SUB).show(ui);
                if button(if favorite { "Favorited ★" } else { "Favorite ☆" }).show(ui).clicked() {
                    flip_fav = true;
                }
            });
            row().width_full().grow(1.).gap(16.).show(ui, |ui| {
                // Single-pass aspect_fit: ZERO manual `height - 239.` pixel subtraction!
                column().grow(1.).height_full().background(VIEWPORT).border(1., EDGE).radius(10.).padding(16.)
                    .show(ui, |ui| {
                        aspect_fit(w as f32 / h.max(1) as f32).show(ui, |ui| {
                            bitmap(&self.assets[idx].preview).size_full().radius(6.).show(ui);
                        });
                    });
                // Single-pass aligned Form metadata inspector!
                column().width(260.).height_full().background(PANEL).border(1., EDGE).radius(10.).padding(16.)
                    .gap(12.).show(ui, |ui| {
                        text("Inspector").font_size(15.).weight(600).color(INK).show(ui);
                        divider().show(ui);
                        form().show(ui, |ui| {
                            field("Collection").show(ui, |ui| {
                                text(collection).font_size(13.).color(INK).show(ui);
                            });
                            field("Format").show(ui, |ui| {
                                text(format).font_size(13.).color(INK).show(ui);
                            });
                            field("Dimensions").show(ui, |ui| {
                                fmt!("{w} × {h}").font_size(13.).color(INK).show(ui);
                            });
                        });
                    });
            });
        });

        if flip_fav {
            self.assets[idx].favorite = !self.assets[idx].favorite;
        }
        if go_back {
            self.selected = None;
        }
    }
}

impl TreeView for FramebankApp {
    fn theme(&self) -> Theme {
        Theme::dark()
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent, _now: std::time::Duration) -> bool {
        if key.phase != KeyPhase::Down {
            return false;
        }
        if key.key == "Escape" && self.selected.is_some() {
            self.selected = None;
            return true;
        }
        false
    }

    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().background(BG).show(ui, |ui| {
            self.header(ui);
            divider().show(ui);
            row().width_full().grow(1.).show(ui, |ui| {
                self.sidebar(ui);
                if let Some(id) = self.selected {
                    self.detail(ui, id);
                } else {
                    self.gallery(ui);
                }
            });
            if modal("Import Media", self.import_modal).show(ui, |ui| {
                text("Drop images or videos into your library folder to import them.").font_size(14.).color(SUB)
                    .show(ui);
                row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                    if button("Close").primary().show(ui).clicked() {
                        self.import_modal = false;
                    }
                });
            }).dismissed()
            {
                self.import_modal = false;
            }
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_source(
        TreeSource::new(FramebankApp::default()),
        plico_desktop::WindowOptions::new()
            .title("Framebank (plico-tree)")
            .initial_inner_size(1180, 760)
            .min_inner_size(800, 560),
    )
}
