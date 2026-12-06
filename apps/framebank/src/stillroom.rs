//! Stillroom — calm Liquid Glass reference wall & single-pass `aspect_fit` photo viewer on `plico-tree`.
use super::*;

const BASE: Color = Color::Literal(0x141820);
const SURFACE: Color = Color::Literal(0x202732);
const LINE: Color = Color::Literal(0x394453);
const TEXT: Color = Color::Literal(0xf2f6fc);
const MUTED: Color = Color::Literal(0xb1bece);
const HEADER: f32 = 62.;
const RADIUS: f32 = 15.;

pub(super) fn theme() -> Theme {
    Theme {
        surface: 0x141820,
        panel: 0x202732,
        foreground: 0xf2f6fc,
        muted: 0xb1bece,
        control: 0x2b3544,
        control_hover: 0x354454,
        control_pressed: 0x425465,
        border: 0x394453,
        selection: 0x334d54,
        accent: 0x9fe1d7,
        accent_hover: 0xb6f4e9,
        accent_pressed: 0x86cfc5,
        on_accent: 0x121923,
        focus: 0xb6f4e9,
        ..Theme::dark()
    }
}

fn glass(intensity: f32) -> LiquidGlass {
    LiquidGlass {
        frost: 0.44,
        refraction: 0.6,
        bevel: 16.,
        rim: 0.48,
        tint: Color::Literal(0x17202c),
        tint_opacity: intensity,
        saturation: 1.08,
        fallback: SURFACE,
        ..LiquidGlass::default()
    }
}

#[derive(Default)]
pub(super) struct PreviewState {
    pub(super) immersive: bool,
    pub(super) inspector_open: bool,
}

impl PreviewState {
    pub(super) fn reset(&mut self) {
        self.immersive = false;
    }

    pub(super) fn leave(&mut self) {
        self.immersive = false;
    }

    pub(super) fn toggle_immersive(&mut self) {
        self.immersive = !self.immersive;
    }
}

impl Library {
    #[rustfmt::skip]
    pub(super) fn draw_stillroom(&mut self, ui: &mut Ui<'_>) {
        let [width, _height] = ui.viewport_size();
        column().size_full().background(BASE).clip(true).show(ui, |ui| {
            row().width_full().height(HEADER).padding_x(20.).gap(12.).align(Align::Center).shrink(0.)
                .material(glass(0.82)).border(1., LINE).show(ui, |ui| {
                    text("Stillroom").font_size(20.).weight(700).color(TEXT).show(ui);
                    if self.selected.is_some() {
                        if button("Wall").icon(&ARROW_LEFT).ghost().show(ui).clicked() {
                            self.back();
                        }
                        spacer().show(ui);
                        if button(if self.stillroom.immersive { "Fit" } else { "Immersive" }).icon(&MAXIMIZE)
                            .ghost().show(ui).clicked()
                        {
                            self.stillroom.toggle_immersive();
                        }
                        if button("Info").icon(&INFO).ghost().show(ui).clicked() {
                            self.stillroom.inspector_open = !self.stillroom.inspector_open;
                        }
                    } else {
                        row().gap(6.).align(Align::Center).show(ui, |ui| {
                            for filter in
                                [Filter::All, Filter::Photo, Filter::Video, Filter::Favorites]
                            {
                                if chip(ui, filter.label(), self.filter == filter) {
                                    self.filter = filter;
                                }
                            }
                        });
                        spacer().show(ui);
                        search_field(ui, "Search Stillroom", &mut self.query, "Filter wall…");
                    }
                });
            if let Some(asset) = self.selected.and_then(|id| self.assets.iter().find(|a| a.id == id)).cloned() {
                let (w, h) = asset.dimensions;
                let ratio = (w as f32 / h.max(1) as f32).max(0.2);
                row().width_full().height(0.).grow(1.).padding(if self.stillroom.immersive { 0. } else { 24. })
                    .gap(16.).align(Align::Stretch).show(ui, |ui| {
                        aspect_fit(ratio).grow(1.).show(ui, |ui| {
                            if button_base("Toggle immersive zoom").size_full()
                                .radius(if self.stillroom.immersive { 0. } else { RADIUS }).clip(true)
                                .show_children(ui, |ui| {
                                    image(&asset.poster).size_full().cover(self.stillroom.immersive).show(ui);
                                }).clicked()
                            {
                                self.stillroom.toggle_immersive();
                            }
                        });
                        if self.stillroom.inspector_open {
                            column().width(260.).height_full().padding(16.).gap(10.).radius(RADIUS)
                                .material(glass(0.86)).border(1., LINE).show(ui, |ui| {
                                    text(asset.title.as_str()).font_size(18.).weight(700).color(TEXT).show(ui);
                                    divider().show(ui);
                                    property_field(ui, "Collection", asset.group);
                                    property_field(ui, "Format", asset.format.as_str());
                                    property_field(
                                        ui,
                                        "Dimensions",
                                        &format!(
                                    "{} × {}",
                                    asset.dimensions.0, asset.dimensions.1
                                ),
                                    );
                                    property_field(ui, "Size", &byte_label(asset.bytes));
                                    spacer().show(ui);
                                    if button(if asset.favorite { "Favorited" } else { "Favorite" }).icon(&STAR)
                                        .primary().width_full().show(ui).clicked()
                                    {
                                        self.favorite(asset.id);
                                    }
                                });
                        }
                    });
            } else {
                let cols = if width >= 1080. {
                    4
                } else if width >= 720. { 3 } else { 2 };
                let results: Vec<Asset> = self.filtered().into_iter().cloned().collect();
                let mut open_id = None;
                scroll().width_full().height(0.).grow(1.).padding(20.).gap(16.).show(ui, |ui| {
                    grid_view(ui, cols, results.len(), |ui, i| {
                        let asset = &results[i];
                        if button_base(asset.title.as_str()).width_full().height(210.).radius(RADIUS).clip(true)
                            .background(SURFACE).border(1., LINE).show_children(ui, |ui| {
                                column().size_full().show(ui, |ui| {
                                    image(&asset.wall_preview).width_full().height(164.).cover(true).show(ui);
                                    row().width_full().height(46.).padding_x(12.).align(Align::Center)
                                        .justify(Justify::SpaceBetween).show(ui, |ui| {
                                            text(asset.title.as_str()).font_size(13.).weight(600).color(TEXT)
                                                .show(ui);
                                            text(asset.format.as_str()).font_size(11.).color(MUTED).show(ui);
                                        });
                                });
                            }).clicked()
                        {
                            open_id = Some(asset.id);
                        }
                    });
                });
                if let Some(id) = open_id {
                    self.select(id);
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "stillroom/tests.rs"]
mod tests;
