use plico::{
    CarouselMotion,
    widgets::{ClothMotion, ClothSurface},
};
use plico_tree::{prelude::*, widgets::cloth_surface};

use super::PHOTOS;

mod drag;
use drag::DragRegion;

const DECK_PHOTOS: [usize; 6] = [6, 2, 5, 4, 1, 3];

pub struct Deck {
    carousel: CarouselMotion,
    cloth: ClothMotion,
    folding: i32,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            carousel: CarouselMotion::new(4),
            cloth: ClothMotion::default(),
            folding: 0,
        }
    }
}

impl Deck {
    pub fn can_add(&self) -> bool {
        self.carousel.item_count() < DECK_PHOTOS.len()
    }

    pub fn add(&mut self) {
        if self.can_add() {
            let index = self.carousel.item_count();
            self.carousel.set_item_count(index + 1);
            self.carousel.select(index);
            self.cloth = ClothMotion::default();
        }
    }

    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>, width: f32, height: f32, card_width: f32, rgb: u32) {
        column().size(width, height).clip(true).show(ui, |ui| {
            let (_, pointer) = ui.widget(DragRegion::new(width, height));
            let pointer = pointer.map(|[x, y]| [x, y - height * 0.5]);
            let card = [card_width, card_width / 0.70];
            let pitch = card_width * 1.10;
            let stage = [card[0] + 104., card[1] + 100.];
            self.advance(ui, width, card, pitch, pointer);
            self.photos(ui, [width, height], stage, card, pitch, Color::Literal(rgb));
        });
        self.page_dots(ui);
    }

    fn advance(
        &mut self,
        ui: &mut Ui<'_>,
        width: f32,
        card: [f32; 2],
        pitch: f32,
        pointer: Option<[f32; 2]>,
    ) {
        if let Some(point) = pointer.filter(|_| self.carousel.drag_origin().is_none()) {
            let slot = (self.carousel.position() + (point[0] - width * 0.5) / pitch).round() as i32;
            if slot != self.folding {
                self.cloth = ClothMotion::default();
                self.folding = slot;
            }
        }
        let reduced = ui.display_preferences().reduce_motion;
        self.carousel.advance(ui.now(), pointer, pitch, reduced);
        if reduced {
            self.cloth = ClothMotion::default();
        } else {
            let origin = self
                .carousel
                .drag_origin()
                .unwrap_or(self.carousel.position());
            let center = width * 0.5 + (self.folding as f32 - origin) * pitch;
            self.cloth
                .advance(ui.now(), pointer.map(|[x, y]| [x - center, y]), card);
        }
        if self.cloth.is_active() || (pointer.is_none() && self.carousel.is_animating()) {
            ui.request_animation_frame();
        }
    }

    #[rustfmt::skip]
    fn photos(
        &self,
        ui: &mut Ui<'_>,
        [width, height]: [f32; 2],
        stage: [f32; 2],
        card: [f32; 2],
        pitch: f32,
        background: Color,
    ) {
        let flat = ClothMotion::default();
        let position = self.carousel.position();
        let front = position.round() as i32;
        let radius = ((width + stage[0]) / (2. * pitch)).ceil() as i32;
        let order = (front - radius..=front + radius).filter(|&i| i != front).chain([front]);
        for slot in order {
            let Some(index) = self.carousel.index_at(slot) else {
                continue;
            };
            let x = (width - stage[0]) * 0.5 + (slot as f32 - position) * pitch;
            if x >= width || x + stage[0] <= 0. {
                continue;
            }
            let y = (height - stage[1]) * 0.5 + if index.is_multiple_of(2) { 5. } else { -5. };
            let tilt = [-0.052, 0.070, -0.044, 0.096, -0.070, 0.052][index];
            let surface = ClothSurface::new(stage, card, background).radius(21.).rotation(tilt)
                .visible_x(-x, width - x);
            let cloth = if slot == self.folding { &self.cloth } else { &flat };
            let (photo, aspect) = &PHOTOS[DECK_PHOTOS[index]];
            column().key(slot).absolute(x, y).size(stage[0], stage[1]).show(ui, |ui| {
                let _ = cloth_surface(ui, surface, cloth, |ui| {
                    let height = card[1].max(card[0] / aspect);
                    let width = height * aspect;
                    image(photo).absolute((card[0] - width) * 0.5, (card[1] - height) * 0.5).size(width, height)
                        .show(ui);
                });
            });
        }
    }

    #[rustfmt::skip]
    fn page_dots(&mut self, ui: &mut Ui<'_>) {
        row().height(24.).padding_x(5.).radius(12.).background(Color::Literal(0x161618)).align(Align::Center)
            .justify(Justify::Center).show(ui, |ui| {
                for index in 0..self.carousel.item_count() {
                    let Some(target) = self.carousel.nearest_slot(index) else {
                        continue;
                    };
                    let opacity = 0.30
                        + 0.70 * (1. - (self.carousel.position() - target as f32).abs()).max(0.);
                    if button_base(format!("Photo {}", index + 1)).key(index).size(17., 24.)
                        .selected(self.carousel.selected_index() == Some(index)).align(Align::Center)
                        .justify(Justify::Center).show_children(ui, |ui| {
                            box_().size(8., 8.).radius(4.).opacity(opacity).background(Color::Literal(0xffffff))
                                .show(ui);
                        }).clicked()
                    {
                        self.carousel.select(index);
                        ui.request_animation_frame();
                    }
                }
            });
    }
}
