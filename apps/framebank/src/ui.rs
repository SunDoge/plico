use crate::{
    Design,
    icons::*,
    media::{Asset, Kind},
};
use plico::{Bitmap, Modifiers, Shortcut, SvgAsset};
use plico_tree::{fmt, prelude::*};
use std::{collections::VecDeque, path::PathBuf};

#[path = "stillroom.rs"]
mod stillroom;

const BG: Color = Color::Literal(0x171613);
const RAIL: Color = Color::Literal(0x1d1c18);
const PANEL: Color = Color::Literal(0x21201c);
const EDGE: Color = Color::Literal(0x35332c);
const INK: Color = Color::Literal(0xf6efe2);
const SUB: Color = Color::Literal(0xb3aa99);
const GOLD: Color = Color::Literal(0xf2c078);
const ACTIVE: Color = Color::Literal(0x3a3022);
const VIEWPORT: Color = Color::Literal(0x100f0e);
const RADIUS: f32 = 10.;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Filter {
    #[default]
    All,
    Photo,
    Video,
    Favorites,
    Field,
    Form,
}

impl Filter {
    fn includes(self, asset: &Asset) -> bool {
        match self {
            Self::All => true,
            Self::Photo => asset.kind == Kind::Photo,
            Self::Video => asset.kind == Kind::Video,
            Self::Favorites => asset.favorite,
            Self::Field => asset.group == "Field notes",
            Self::Form => asset.group == "Form studies",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All assets",
            Self::Photo => "Images",
            Self::Video => "Videos",
            Self::Favorites => "Favorites",
            Self::Field => "Field notes",
            Self::Form => "Form studies",
        }
    }
}

#[derive(Default, Clone, PartialEq)]
pub struct Playback {
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub ended: bool,
    pub muted: bool,
    pub seekable: bool,
    pub error: Option<String>,
}

#[allow(dead_code)]
pub enum Effect {
    Import,
    Save,
    Open(PathBuf),
    Copy(String),
    LoadVideo(u64),
    StopVideo,
    Pause(bool),
    Seek(f64),
    Mute(bool),
}

pub struct Library {
    pub design: Design,
    stillroom: stillroom::PreviewState,
    pub assets: Vec<Asset>,
    pub effects: VecDeque<Effect>,
    pub notice: String,
    pub playback: Option<Playback>,
    pub video_frame: Option<Bitmap>,
    pub importing: bool,
    pub selected: Option<u64>,
    pub video_inline: bool,
    query: String,
    search_focus: bool,
    filter: Filter,
    related: bool,
    zoom: f32,
    pan: f32,
    next_id: u64,
}

impl Library {
    pub fn new(assets: Vec<Asset>, video_inline: bool, design: Design) -> Self {
        let mut result = Self {
            design,
            stillroom: stillroom::PreviewState::default(),
            assets: Vec::new(),
            effects: VecDeque::new(),
            notice: String::new(),
            playback: None,
            video_frame: None,
            importing: false,
            selected: None,
            video_inline,
            query: String::new(),
            search_focus: false,
            filter: Filter::All,
            related: false,
            zoom: 1.,
            pan: 0.5,
            next_id: 0,
        };
        for asset in assets {
            result.insert(asset);
        }
        result
    }

    pub fn insert(&mut self, mut asset: Asset) -> bool {
        if asset.path.is_some()
            && self
                .assets
                .iter()
                .any(|existing| existing.path == asset.path)
        {
            return false;
        }
        self.next_id += 1;
        asset.id = self.next_id;
        self.assets.push(asset);
        true
    }

    fn filtered(&self) -> Vec<&Asset> {
        let query = self.query.to_lowercase();
        self.assets
            .iter()
            .filter(|asset| self.filter.includes(asset) && asset.search(&query))
            .collect()
    }

    pub fn select(&mut self, id: u64) {
        let Some(asset) = self.assets.iter().find(|asset| asset.id == id) else {
            return;
        };
        if self.selected == Some(id) {
            return;
        }
        self.effects.push_back(Effect::StopVideo);
        self.selected = Some(id);
        self.stillroom.reset();
        self.playback = None;
        self.video_frame = None;
        self.zoom = 1.;
        self.pan = 0.5;
        if asset.kind == Kind::Video && self.video_inline {
            self.effects.push_back(Effect::LoadVideo(id));
        }
    }

    fn back(&mut self) {
        self.effects.push_back(Effect::StopVideo);
        let photo = self.selected.filter(|id| {
            self.design == Design::Stillroom
                && self
                    .assets
                    .iter()
                    .any(|asset| asset.id == *id && asset.kind == Kind::Photo)
        });
        self.selected = None;
        self.stillroom.leave(photo);
        self.playback = None;
        if self.design == Design::Framebank {
            self.related = false;
        }
    }

    fn move_selection(&mut self, advance: bool) {
        let results = self.filtered();
        let Some(index) = results
            .iter()
            .position(|asset| Some(asset.id) == self.selected)
        else {
            return;
        };
        let target = if advance {
            index.checked_add(1)
        } else {
            index.checked_sub(1)
        };
        if let Some(id) = target
            .and_then(|index| results.get(index))
            .map(|asset| asset.id)
        {
            self.select(id);
        }
    }

    fn favorite(&mut self, id: u64) {
        if let Some(asset) = self.assets.iter_mut().find(|asset| asset.id == id) {
            asset.favorite = !asset.favorite;
            self.effects.push_back(Effect::Save);
        }
    }

    fn zoom_by(&mut self, scale: f32) {
        self.zoom = (self.zoom * scale).clamp(1., 4.);
        if self.zoom == 1. {
            self.pan = 0.5;
        }
    }

    fn toggle_video(&mut self) {
        if let Some(playback) = &self.playback {
            self.effects
                .push_back(Effect::Pause(!playback.paused && !playback.ended));
        }
    }

    pub fn on_key_event(&mut self, key: &plico_desktop::KeyEvent) -> bool {
        let plain = |name| Shortcut::new(name, Modifiers::empty()).matches(key);
        if Shortcut::primary("o").matches(key) {
            self.effects.push_back(Effect::Import);
        } else if Shortcut::primary("f").matches(key) {
            self.search_focus = true;
        } else if let Some(id) = self.selected {
            if plain("Escape") {
                self.back();
            } else if plain("ArrowLeft") {
                self.move_selection(false);
            } else if plain("ArrowRight") {
                self.move_selection(true);
            } else if plain("z") && self.design == Design::Stillroom {
                self.stillroom.toggle_immersive();
            } else if plain("f") {
                self.favorite(id);
            } else if plain("Space") || plain(" ") {
                self.toggle_video();
            } else {
                return false;
            }
        } else {
            return false;
        }
        true
    }

    #[rustfmt::skip]
    #[component]
    fn header(&mut self, ui: &mut Ui<'_>) {
        row().height(66.).width_full().padding_x(22.).gap(14.).align(Align::Center).shrink(0.).background(RAIL)
            .show(ui, |ui| {
                row().width(173.).gap(9.).align(Align::Center).show(ui, |ui| {
                    column().width(34.).height(34.).align(Align::Center).justify(Justify::Center).background(GOLD)
                        .radius(RADIUS).show(ui, |ui| {
                            svg(&APERTURE).size(21., 21.).color(BG).show(ui);
                        });
                    text("Framebank").font_size(20.).weight(750).color(INK).show(ui);
                });
                row().width(0.).grow(1.).height(38.).align(Align::Center).gap(8.).padding_x(10.).background(BG)
                    .border(1., EDGE).radius(RADIUS).show(ui, |ui| {
                        svg(&SEARCH).size(17., 17.).color(SUB).show(ui);
                        let search = text_input("Search assets", &mut self.query)
                            .placeholder("Search by title, collection or format")
                            .request_focus(std::mem::take(&mut self.search_focus)).background(BG).borderless()
                            .padding_zero().height(34.).width(0.).grow(1.).show(ui);
                        if search.changed() && self.selected.is_some() {
                            self.back();
                        }
                        if !self.query.is_empty()
                            && component_view(|ui| icon_button(ui, "Clear search", &X, false)).show(ui)
                        {
                            self.query.clear();
                        }
                    });
                if button("Import files").icon(&PLUS).primary().height(38.).radius(RADIUS).disabled(self.importing)
                    .show(ui).clicked()
                {
                    self.effects.push_back(Effect::Import);
                }
            });
    }

    #[rustfmt::skip]
    #[component]
    fn sidebar(&mut self, ui: &mut Ui<'_>) {
        column().width(196.).height_full().shrink(0.).background(RAIL).padding_x(15.).padding_top(23.)
            .padding_bottom(17.).gap(7.).show(ui, |ui| {
                component_view(|ui| heading(ui, "LIBRARY")).show(ui);
                for (filter, icon_asset) in [
                    (Filter::All, &LAYOUT_GRID),
                    (Filter::Photo, &IMAGE),
                    (Filter::Video, &FILM),
                    (Filter::Favorites, &STAR),
                ] {
                    self.nav(ui, filter, icon_asset);
                }
                box_().height(1.).width_full().background(EDGE).margin_top(12.).margin_bottom(12.).show(ui);
                component_view(|ui| heading(ui, "COLLECTIONS")).show(ui);
                for filter in [Filter::Field, Filter::Form] {
                    self.nav(ui, filter, &FOLDER);
                }
                spacer().show(ui);
                row().align(Align::Center).gap(7.).padding_x(6.).show(ui, |ui| {
                    box_().width(7.).height(7.).radius(3.5).corner_smoothing(0.).background(GOLD).show(ui);
                    text("Local library").font_size(12.).color(SUB).show(ui);
                });
            });
    }

    #[rustfmt::skip]
    fn nav(&mut self, ui: &mut Ui<'_>, filter: Filter, icon_asset: &SvgAsset) {
        let active = self.filter == filter;
        if button_base(filter.label()).key(filter.label()).selected(active).width_full().height(38.).padding_x(9.)
            .radius(8.).align(Align::Center).gap(9.).background(if active { ACTIVE } else { RAIL })
            .hover_background(PANEL).show_children(ui, |ui| {
                svg(icon_asset).size(16., 16.).color(if active { GOLD } else { SUB }).show(ui);
                text(filter.label()).font_size(13.).color(if active { GOLD } else { INK }).show(ui);
            }).clicked()
        {
            self.filter = filter;
        }
    }

    #[rustfmt::skip]
    fn gallery(&mut self, ui: &mut Ui<'_>, width: f32) {
        let columns = if width >= 1080. {
            4
        } else if width >= 730. { 3 } else { 2 };
        let card_width = ((width - 56. - (columns as f32 - 1.) * 15.) / columns as f32).floor();
        let mut clicked = None;
        let mut starred = None;
        scroll().width(0.).grow(1.).height_full().padding_x(26.).padding_top(28.).padding_bottom(24.).gap(20.)
            .show(ui, |ui| {
                let results = self.filtered();
                column().gap(7.).show(ui, |ui| {
                    text(if self.query.is_empty() { self.filter.label() } else { "Search results" }).weight(750)
                        .font_size(33.).color(INK).show(ui);
                    fmt!(
                    "{} {}",
                    results.len(),
                    if results.len() == 1 {
                        "asset"
                    } else {
                        "assets"
                    }
                ).font_size(13.).color(SUB).show(ui);
                });
                if results.is_empty() {
                    column().width_full().height(225.).border(1., EDGE).radius(RADIUS).background(PANEL)
                        .align(Align::Center).justify(Justify::Center).gap(10.).show(ui, |ui| {
                            svg(&SEARCH).size(26., 26.).color(SUB).show(ui);
                            text(
                                if self.filter == Filter::Favorites && self.query.is_empty() {
                                    "No favorites yet"
                                } else {
                                    "No matching assets"
                                },
                            ).font_size(19.).weight(650).color(INK).show(ui);
                            text(
                                if self.filter == Filter::Favorites && self.query.is_empty() {
                                    "Star an asset to keep it here."
                                } else {
                                    "Try another search or choose a different collection."
                                },
                            ).font_size(13.).color(SUB).show(ui);
                        });
                }
                for group in results.chunks(columns) {
                    row().key(group[0].id).gap(15.).shrink(0.).show(ui, |ui| {
                        for &asset in group {
                            let (open, star) = asset_card(ui, asset, card_width);
                            if open {
                                clicked = Some(asset.id);
                            }
                            if star {
                                starred = Some(asset.id);
                            }
                        }
                    });
                }
            });
        if let Some(id) = starred {
            self.favorite(id);
        }
        if let Some(id) = clicked {
            self.select(id);
        }
    }

    #[rustfmt::skip]
    #[component]
    fn detail(&mut self, ui: &mut Ui<'_>, asset: &Asset, width: f32) {
        let sidebar_w = if width >= 1080. { 294. } else { 248. };
        let stage_width = (width - sidebar_w - 58.).max(260.);
        column().width_full().height(0.).grow(1.).padding(18.).gap(13.).show(ui, |ui| {
            row().height(40.).width_full().shrink(0.).gap(10.).align(Align::Center).show(ui, |ui| {
                if button("Library").icon(&ARROW_LEFT).height(36.).radius(8.).show(ui).clicked() {
                    self.back();
                }
                box_().width(1.).height(22.).background(EDGE).show(ui);
                text(asset.title.as_str()).font_size(19.).weight(700).color(INK).ellipsis(true).show(ui);
                spacer().show(ui);
                if asset.kind == Kind::Photo {
                    if self.zoom > 1. {
                        if component_view(|ui| {
                            icon_button(ui, "Pan left", &CHEVRON_LEFT, self.pan <= 0.)
                        }).show(ui)
                        {
                            self.pan = (self.pan - 0.2).max(0.);
                        }
                        if component_view(|ui| {
                            icon_button(ui, "Pan right", &CHEVRON_RIGHT, self.pan >= 1.)
                        }).show(ui)
                        {
                            self.pan = (self.pan + 0.2).min(1.);
                        }
                    }
                    if component_view(|ui| {
                        icon_button(ui, "Zoom out", &ZOOM_OUT, self.zoom <= 1.)
                    }).show(ui)
                    {
                        self.zoom_by(0.8);
                    }
                    if button(format!("{:.0}%", self.zoom * 100.)).icon(&MAXIMIZE)
                        .aria_label("Reset zoom to fit").width(86.).height(35.).radius(8.).show(ui).clicked()
                    {
                        self.zoom = 1.;
                        self.pan = 0.5;
                    }
                    if component_view(|ui| {
                        icon_button(ui, "Zoom in", &ZOOM_IN, self.zoom >= 4.)
                    }).show(ui)
                    {
                        self.zoom_by(1.25);
                    }
                }
                if component_view(|ui| {
                    icon_button(ui, "Open original file", &EXTERNAL_LINK,
                        asset.path.is_none() && asset.kind == Kind::Photo)
                }).show(ui)
                {
                    self.effects.push_back(Effect::Open(asset.path.clone().unwrap_or_default()));
                }
                if star_button(ui, asset.favorite) {
                    self.favorite(asset.id);
                }
            });
            row().width_full().height(0.).grow(1.).gap(14.).align(Align::Stretch).show(ui, |ui| {
                column().width(0.).min_width(0.).height_full().grow(1.).gap(8.).clip(true).show(ui, |ui| {
                    self.stage(ui, asset);
                    if asset.kind == Kind::Video {
                        self.video_controls(ui, asset);
                    }
                    self.filmstrip(ui, asset.id, stage_width);
                });
                self.inspector(ui, asset, sidebar_w);
            });
        });
    }

    #[rustfmt::skip]
    fn stage(&self, ui: &mut Ui<'_>, asset: &Asset) {
        let (w, h) = asset.dimensions;
        let ratio = w.max(1) as f32 / h.max(1) as f32;
        scroll().key(asset.id).width_full().height(0.).grow(1.).min_height(150.).background(VIEWPORT).radius(RADIUS)
            .border(1., EDGE).aria_label("Media preview").zoomed_content(ratio, self.zoom, self.pan).show(ui, |ui| {
                if let Some(frame) = self.video_frame.as_ref().filter(|_| asset.kind == Kind::Video) {
                    bitmap(frame).size_full().show(ui);
                } else {
                    image(&asset.poster).size_full().show(ui);
                }
            });
    }

    #[rustfmt::skip]
    #[component]
    fn video_controls(&mut self, ui: &mut Ui<'_>, asset: &Asset) {
        row().height(36.).shrink(0.).align(Align::Center).gap(8.).padding_x(6.).show(ui, |ui| {
            if let Some(playback) = self.playback.clone() {
                if let Some(error) = &playback.error {
                    text(error.as_str()).font_size(12.).color(SUB).ellipsis(true).show(ui);
                } else {
                    if component_view(|ui| {
                        icon_button(ui, if playback.paused || playback.ended { "Play" } else { "Pause" },
                            if playback.paused || playback.ended { &PLAY } else { &PAUSE }, false)
                    }).show(ui)
                    {
                        self.toggle_video();
                    }
                    text(time_label(playback.position)).font_size(12.).color(SUB).show(ui);
                    let duration = playback.duration.max(asset.duration).max(0.1);
                    let mut position = playback.position.clamp(0., duration);
                    if playback.seekable
                        && slider("Playback position", &mut position, 0. ..=duration).width(0.).grow(1.).show(ui)
                            .changed()
                    {
                        self.effects.push_back(Effect::Seek(position));
                    }
                    text(time_label(duration)).font_size(12.).color(SUB).show(ui);
                    if component_view(|ui| {
                        icon_button(ui, if playback.muted { "Unmute" } else { "Mute" },
                            if playback.muted { &VOLUME_X } else { &VOLUME_2 }, false)
                    }).show(ui)
                    {
                        self.effects.push_back(Effect::Mute(!playback.muted));
                    }
                }
            } else {
                if button("Play in system player").icon(&PLAY).height(32.).radius(8.).show(ui).clicked() {
                    self.effects.push_back(Effect::Open(asset.path.clone().unwrap_or_default()));
                }
                text(time_label(asset.duration)).font_size(12.).color(SUB).show(ui);
            }
        });
    }

    #[rustfmt::skip]
    #[component]
    fn filmstrip(&mut self, ui: &mut Ui<'_>, active: u64, width: f32) {
        let mut selected = None;
        row().height(68.).width_full().shrink(0.).padding_x(8.).gap(9.).align(Align::Center).radius(RADIUS)
            .background(PANEL).border(1., EDGE).show(ui, |ui| {
                if component_view(|ui| icon_button(ui, "Previous asset", &CHEVRON_LEFT, false)).show(ui) {
                    self.move_selection(false);
                }
                row().width(0.).grow(1.).height(56.).clip(true).align(Align::Center).gap(6.).show(ui, |ui| {
                    let assets = self.filtered();
                    let limit = ((width - 106.) / 64.).floor().max(1.) as usize;
                    let position = assets.iter().position(|asset| asset.id == active).unwrap_or_default();
                    let start = position.saturating_sub(limit / 2).min(assets.len().saturating_sub(limit));
                    for asset in assets.into_iter().skip(start).take(limit) {
                        if button_base(asset.title.as_str()).key(asset.id).selected(active == asset.id).width(58.)
                            .height(42.).shrink(0.).radius(7.).clip(true).align(Align::Center)
                            .justify(Justify::Center).border(if active == asset.id { 2. } else { 1. },
                                if active == asset.id { GOLD } else { EDGE }).show_children(ui, |ui| {
                                    image(&asset.thumbnail).width(52.).height(33.).show(ui);
                                }).clicked()
                        {
                            selected = Some(asset.id);
                        }
                    }
                });
                if component_view(|ui| icon_button(ui, "Next asset", &CHEVRON_RIGHT, false)).show(ui) {
                    self.move_selection(true);
                }
            });
        if let Some(id) = selected {
            self.select(id);
        }
    }

    #[rustfmt::skip]
    #[component]
    fn inspector(&mut self, ui: &mut Ui<'_>, asset: &Asset, width: f32) {
        column().width(width).height_full().shrink(0.).radius(RADIUS).background(PANEL).border(1., EDGE).clip(true)
            .show(ui, |ui| {
                row().height(48.).shrink(0.).padding(7.).gap(5.).width_full().show(ui, |ui| {
                    for (related, label, icon_asset) in
                        [(false, "Details", &INFO), (true, "Related", &SPARKLES)]
                    {
                        if button(label).key(label).icon(icon_asset).width(0.).grow(1.).radius(8.)
                            .background(if self.related == related { ACTIVE } else { PANEL }).show(ui).clicked()
                        {
                            self.related = related;
                        }
                    }
                });
                scroll().width_full().height(0.).grow(1.).padding(14.).gap(13.).show(ui, |ui| {
                    if self.related {
                        self.related_assets(ui, asset);
                    } else {
                        row().align(Align::Center).gap(7.).show(ui, |ui| {
                            svg(if asset.kind == Kind::Photo { &IMAGE } else { &FILM }).size(15., 15.).color(GOLD)
                                .show(ui);
                            text(if asset.kind == Kind::Photo { "Image" } else { "Video" }).font_size(12.)
                                .color(GOLD).show(ui);
                        });
                        text(asset.title.as_str()).font_size(22.).weight(740).color(INK).show(ui);
                        component_view(line).show(ui);
                        component_view(|ui| heading(ui, "FILE DETAILS")).show(ui);
                        property_field("Collection", asset.group).show(ui);
                        property_field("Format", asset.format.as_str()).show(ui);
                        property_field(
                            "Dimensions",
                            format!("{} × {}", asset.dimensions.0, asset.dimensions.1),
                        ).show(ui);
                        property_field("File size", byte_label(asset.bytes)).show(ui);
                        if asset.kind == Kind::Video {
                            property_field("Duration", time_label(asset.duration)).show(ui);
                        }
                        component_view(line).show(ui);
                        component_view(|ui| heading(ui, "COLOR PALETTE")).show(ui);
                        row().width_full().gap(5.).show(ui, |ui| {
                            for &[r, g, b] in &asset.palette {
                                let value = u32::from_be_bytes([0, r, g, b]);
                                let hex = format!("#{value:06X}");
                                if button_base(format!("Copy {hex}")).key(value as u64).width(0.).grow(1.)
                                    .height(35.).radius(6.).background(Color::Literal(value)).border(1., EDGE)
                                    .show_children(ui, |_| {}).clicked()
                                {
                                    self.effects.push_back(Effect::Copy(hex.clone()));
                                    self.notice = format!("Copied {hex}");
                                }
                            }
                        });
                        component_view(line).show(ui);
                        component_view(|ui| heading(ui, "SOURCE")).show(ui);
                        text(asset.source()).font_size(12.).color(SUB).ellipsis(true).show(ui);
                        if asset.path.is_some()
                            && button("Copy path").icon(&COPY).ghost().height(32.).show(ui).clicked()
                        {
                            self.effects.push_back(Effect::Copy(asset.source().to_owned()));
                            self.notice = "Copied file path".into();
                        }
                    }
                });
            });
    }

    #[rustfmt::skip]
    fn related_assets(&mut self, ui: &mut Ui<'_>, active: &Asset) {
        let mut similar: Vec<_> = self.assets.iter().filter(|asset| asset.id != active.id)
            .map(|asset| (active.similar(asset), asset)).collect();
        similar.sort_unstable_by_key(|(distance, asset)| (*distance, asset.id));
        heading(ui, "SIMILAR COLORS");
        let mut selected = None;
        for (_, asset) in similar.into_iter().take(4) {
            if button_base(asset.title.as_str()).key(asset.id).width_full().height(68.).align(Align::Center).gap(8.)
                .padding_x(6.).radius(8.).background(BG).hover_background(ACTIVE).show_children(ui, |ui| {
                    image(&asset.thumbnail).width(72.).height(45.).show(ui);
                    text(asset.title.as_str()).font_size(12.).color(INK).ellipsis(true).show(ui);
                }).clicked()
            {
                selected = Some(asset.id);
            }
        }
        if let Some(id) = selected {
            if !self.filtered().iter().any(|asset| asset.id == id) {
                self.filter = Filter::All;
                self.query.clear();
            }
            self.select(id);
        }
    }

    #[rustfmt::skip]
    #[component]
    fn draw(&mut self, ui: &mut Ui<'_>) {
        let width = ui.viewport_width();
        column().size_full().background(BG).clip(true).show(ui, |ui| {
            component_view(|ui| self.header(ui)).show(ui);
            component_view(line).show(ui);
            if let Some(asset) = self.selected.and_then(|id| self.assets.iter().find(|asset| id == asset.id))
                .cloned()
            {
                component_view(|ui| self.detail(ui, &asset, width)).show(ui);
            } else {
                row().width_full().height(0.).grow(1.).show(ui, |ui| {
                    component_view(|ui| self.sidebar(ui)).show(ui);
                    component_view(|ui| self.gallery(ui, width - 196.)).show(ui);
                });
            }
            if self.importing || !self.notice.is_empty() {
                row().height(28.).shrink(0.).width_full().padding_x(16.).align(Align::Center).background(RAIL)
                    .show(ui, |ui| {
                        let message = if self.importing { "Reading media…" } else { self.notice.as_str() };
                        text(message).font_size(12.).color(SUB).ellipsis(true).show(ui);
                    });
            }
        });
    }
}

impl TreeView for Library {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        match self.design {
            Design::Framebank => component_view(|ui| self.draw(ui)).show(ui),
            Design::Stillroom => component_view(|ui| self.draw_stillroom(ui)).show(ui),
        }
    }

    fn theme(&self) -> Theme {
        if self.design == Design::Stillroom {
            return stillroom::theme();
        }
        Theme {
            surface: 0x171613,
            panel: 0x21201c,
            control: 0x292720,
            border: 0x35332c,
            foreground: 0xf6efe2,
            muted: 0xb3aa99,
            accent: 0xf2c078,
            on_accent: 0x171613,
            accent_hover: 0xffd396,
            accent_pressed: 0xe5af69,
            focus: 0xffd396,
            control_hover: 0x40372a,
            control_pressed: 0x4b3e2b,
            selection: 0x54402d,
            ..Theme::dark()
        }
    }
}

#[rustfmt::skip]
fn heading(ui: &mut Ui<'_>, label: &str) {
    text(label).font_size(11.).weight(740).color(SUB).show(ui);
}

#[rustfmt::skip]
fn line(ui: &mut Ui<'_>) {
    box_().width_full().height(1.).shrink(0.).background(EDGE).show(ui);
}

#[rustfmt::skip]
fn asset_card(ui: &mut Ui<'_>, asset: &Asset, width: f32) -> (bool, bool) {
    let mut result = (false, false);
    column().key(asset.id).width(width).shrink(0.).radius(RADIUS).clip(true).border(1., EDGE).background(PANEL)
        .show(ui, |ui| {
            let height = ((width - 2.) * 0.625).round();
            result.0 = button_base(asset.title.as_str()).width_full().height(height).justify(Justify::Center)
                .align(Align::Center).background(VIEWPORT).show_children(ui, |ui| {
                    image(&asset.thumbnail).width(width - 2.).height(height).cover(true).show(ui);
                }).clicked();
            row().height(59.).width_full().padding_x(10.).align(Align::Center).gap(7.).show(ui, |ui| {
                column().width(0.).grow(1.).gap(4.).show(ui, |ui| {
                    text(asset.title.as_str()).font_size(14.).weight(670).color(INK).ellipsis(true).show(ui);
                    row().align(Align::Center).gap(5.).show(ui, |ui| {
                        svg(if asset.kind == Kind::Photo { &IMAGE } else { &FILM }).size(12., 12.).color(SUB)
                            .show(ui);
                        text(asset.format.as_str()).font_size(10.).color(SUB).show(ui);
                        text("·").font_size(10.).color(SUB).show(ui);
                        text(if asset.kind == Kind::Video {
                            time_label(asset.duration)
                        } else {
                            format!("{} × {}", asset.dimensions.0, asset.dimensions.1)
                        }).font_size(10.).color(SUB).ellipsis(true).show(ui);
                    });
                });
                result.1 = star_button(ui, asset.favorite);
            });
        });
    result
}

#[rustfmt::skip]
fn icon_button(ui: &mut Ui<'_>, label: &str, icon_asset: &SvgAsset, disabled: bool) -> bool {
    button("").icon(icon_asset).aria_label(label).ghost().width(35.).height(35.).radius(8.).disabled(disabled).show(ui)
        .clicked()
}

#[rustfmt::skip]
fn star_button(ui: &mut Ui<'_>, selected: bool) -> bool {
    let label = if selected { "Remove from favorites" } else { "Add to favorites" };
    button_base(label).selected(selected).width(35.).height(35.).radius(8.).align(Align::Center)
        .justify(Justify::Center).hover_background(ACTIVE).show_children(ui, |ui| {
            svg(&STAR).size(17., 17.).color(if selected { GOLD } else { SUB }).show(ui);
        }).clicked()
}

fn time_label(seconds: f64) -> String {
    let seconds = seconds.max(0.) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn byte_label(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}
