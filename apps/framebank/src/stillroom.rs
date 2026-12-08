//! Stillroom — calm Liquid Glass reference wall & single-pass `aspect_fit` photo viewer on `plico-tree`.
use super::*;
use plico::SpringOptions;
use plico_tree::{
    component,
    widgets::{SharedImage, glass_surface},
};
use std::time::Duration;

#[path = "stillroom/inspector.rs"]
mod inspector;
#[path = "stillroom/wall.rs"]
mod wall;

const BASE: Color = Color::Literal(0x141820);
const SURFACE: Color = Color::Literal(0x202732);
const LINE: Color = Color::Literal(0x394453);
const TEXT: Color = Color::Literal(0xf2f6fc);
const MUTED: Color = Color::Literal(0xb1bece);
const HEADER: f32 = 62.;
const RADIUS: f32 = 15.;
// Magic Move's spring from MyGO Gallery. See apps/stillroom/README.md.
const TILE_FLIGHT: SpringOptions = SpringOptions {
    duration: Duration::from_millis(450),
    bounce: 0.12,
    ..SpringOptions::SMOOTH
};
const RETURN_FLIGHT: SpringOptions = SpringOptions {
    duration: Duration::from_millis(330),
    bounce: 0.,
    ..TILE_FLIGHT
};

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
    picture: SharedImage,
    returning: Option<u64>,
    wall_offset: f32,
    restore_wall_offset: bool,
}

impl PreviewState {
    pub(super) fn reset(&mut self) {
        self.immersive = false;
        self.picture = SharedImage::default();
        self.returning = None;
    }

    pub(super) fn leave(&mut self, photo: Option<u64>) {
        self.immersive = false;
        self.returning = photo;
        self.restore_wall_offset = true;
        if photo.is_some() {
            self.picture.retarget(RETURN_FLIGHT);
        }
    }

    pub(super) fn toggle_immersive(&mut self) {
        self.immersive = !self.immersive;
        self.picture.retarget(RETURN_FLIGHT);
    }
}

impl Library {
    #[rustfmt::skip]
    #[component]
    pub(super) fn draw_stillroom(&mut self, ui: &mut Ui<'_>) {
        let width = ui.viewport_width();
        column().size_full().background(BASE).clip(true).show(ui, |ui| {
            if let Some(asset) = self.selected.and_then(|id| self.assets.iter().find(|a| a.id == id)).cloned() {
                component_view(|ui| self.stillroom_preview(ui, &asset, width)).show(ui);
            } else {
                component_view(|ui| self.stillroom_header(ui)).show(ui);
                component_view(|ui| self.stillroom_wall(ui, width)).show(ui);
            }
        });
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn stillroom_header(&mut self, ui: &mut Ui<'_>) {
        row().width_full().height(HEADER).padding_x(20.).gap(12.).align(Align::Center).shrink(0.).show(ui, |ui| {
            let _ = glass_surface(ui, glass(0.82), 0., 1.);
            text("Stillroom").font_size(20.).weight(700).color(TEXT).show(ui);
            for filter in [Filter::All, Filter::Photo, Filter::Video, Filter::Favorites] {
                if ui.keyed(filter, |ui| {
                    chip(filter.label(), self.filter == filter).show(ui)
                }) {
                    self.filter = filter;
                }
            }
            spacer().show(ui);
            search_field("Search Stillroom", &mut self.query).placeholder("Filter wall…").width(220.)
                .request_focus(std::mem::take(&mut self.search_focus)).show(ui);
            if button("Import").icon(&PLUS).primary().disabled(self.importing).show(ui).clicked() {
                self.effects.push_back(Effect::Import);
            }
        });
    }

    #[rustfmt::skip]
    #[component]
    fn stillroom_preview(&mut self, ui: &mut Ui<'_>, asset: &Asset, width: f32) {
        let inspector_width = if width >= 1080. { 284. } else { 236. };
        row().height(0.).grow(1.).width_full().padding(14.).gap(14.).align(Align::Stretch).show(ui, |ui| {
            column().width(0.).min_width(0.).height_full().grow(1.).gap(10.).show(ui, |ui| {
                component_view(|ui| self.stillroom_toolbar(ui, asset)).show(ui);
                component_view(|ui| self.stillroom_picture(ui, asset)).show(ui);
                if asset.kind == Kind::Video {
                    component_view(|ui| self.video_controls(ui, asset)).show(ui);
                }
                component_view(|ui| {
                    self.stillroom_strip(ui, asset.id, width - inspector_width - 42.)
                }).show(ui);
            });
            component_view(|ui| self.stillroom_inspector(ui, asset, inspector_width)).show(ui);
        });
    }

    #[rustfmt::skip]
    #[component]
    fn stillroom_toolbar(&mut self, ui: &mut Ui<'_>, asset: &Asset) {
        row().height(48.).width_full().shrink(0.).padding_x(14.).gap(8.).align(Align::Center).show(ui, |ui| {
            let _ = glass_surface(ui, glass(0.72), 24., 0.);
            if component_view(|ui| icon_button(ui, "Back to library", &ARROW_LEFT, false)).show(ui) {
                self.back();
                ui.request_rebuild();
            }
            text(asset.title.as_str()).font_size(15.).weight(700).color(TEXT).grow(1.).ellipsis(true).show(ui);
            let count = self.filtered();
            if let Some(index) = count.iter().position(|candidate| candidate.id == asset.id) {
                text(format!("{} / {}", index + 1, count.len())).font_size(12.).color(MUTED).show(ui);
            }
            if asset.kind == Kind::Photo
                && button(if self.stillroom.immersive { "Fit" } else { "Fill" }).icon(&MAXIMIZE).ghost().height(34.)
                    .radius(9.).show(ui).clicked()
            {
                self.stillroom.toggle_immersive();
                ui.request_rebuild();
            }
            if component_view(|ui| {
                icon_button(ui, "Open original file", &EXTERNAL_LINK,
                    asset.path.is_none() && asset.kind == Kind::Photo)
            }).show(ui)
            {
                self.effects.push_back(Effect::Open(asset.path.clone().unwrap_or_default()));
            }
            if component_view(|ui| {
                icon_button(ui, if asset.favorite { "Remove favorite" } else { "Add favorite" }, &STAR, false)
            }).show(ui)
            {
                self.favorite(asset.id);
            }
        });
    }

    #[rustfmt::skip]
    fn stillroom_picture(&mut self, ui: &mut Ui<'_>, asset: &Asset) {
        let (w, h) = asset.dimensions;
        let ratio = w.max(1) as f32 / h.max(1) as f32;
        if asset.kind == Kind::Video {
            aspect_fit(ratio).show(ui, |ui| {
                column().size_full().radius(RADIUS).clip(true).show(ui, |ui| {
                    if let Some(frame) = &self.video_frame {
                        bitmap(frame).size_full().show(ui);
                    } else {
                        image(&asset.poster).size_full().content_transition().show(ui);
                    }
                });
            });
            return;
        }
        let mut toggle = false;
        let draw = |ui: &mut Ui<'_>, fill: bool| {
            button_base("Toggle immersive zoom").size_full().radius(RADIUS).show_children(ui, |ui| {
                image(&asset.poster).size_full().cover(fill).radius(RADIUS).shared_element(&self.stillroom.picture)
                    .content_transition().show(ui);
            }).clicked()
        };
        if self.stillroom.immersive {
            column().width_full().height(0.).grow(1.).show(ui, |ui| toggle = draw(ui, true));
        } else {
            toggle = aspect_fit(ratio).show(ui, |ui| draw(ui, false));
        }
        if toggle {
            self.stillroom.toggle_immersive();
            ui.request_rebuild();
        }
    }

    #[rustfmt::skip]
    #[component]
    fn stillroom_strip(&mut self, ui: &mut Ui<'_>, active: u64, width: f32) {
        let mut target = None;
        let mut advance = None;
        let assets = self.filtered();
        let limit = ((width - 110.) / 59.).floor().max(1.) as usize;
        let position = assets.iter().position(|asset| asset.id == active).unwrap_or_default();
        let start = position.saturating_sub(limit / 2).min(assets.len().saturating_sub(limit));
        row().height(50.).width_full().shrink(0.).padding_x(6.).gap(4.).align(Align::Center).justify(Justify::Center)
            .show(ui, |ui| {
                let _ = glass_surface(ui, glass(0.75), RADIUS, 1.);
                if component_view(|ui| {
                    icon_button(ui, "Previous asset", &CHEVRON_LEFT, position == 0)
                }).show(ui)
                {
                    advance = Some(false);
                }
                for asset in assets.iter().skip(start).take(limit) {
                    let selected = asset.id == active;
                    if button_base(asset.title.as_str()).key(asset.id).selected(selected).width(55.).height(39.)
                        .shrink(0.).radius(8.).clip(true).border(2., if selected { Color::Accent } else { LINE })
                        .show_children(ui, |ui| {
                            image(&asset.thumbnail).size_full().cover(true).show(ui)
                        }).clicked()
                    {
                        target = Some(asset.id);
                    }
                }
                if component_view(|ui| {
                    icon_button(ui, "Next asset", &CHEVRON_RIGHT, position + 1 >= assets.len())
                }).show(ui)
                {
                    advance = Some(true);
                }
            });
        if let Some(advance) = advance {
            self.move_selection(advance);
        }
        if let Some(id) = target {
            self.select(id);
        }
    }
}

#[cfg(test)]
#[path = "stillroom/tests.rs"]
mod tests;
