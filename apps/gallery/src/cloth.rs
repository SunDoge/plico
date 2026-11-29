//! Spring-grid photo demo, inspired by rit3zh/glass-reflection-android (MIT).
use plico::{ImageAsset, prelude::*};

const CARD: [f32; 2] = [152., 160.];
const STAGE: [f32; 2] = [220., 197.];

// Reuse the repository's existing Unsplash photo fixtures.
static PHOTOS: [(ImageAsset, f32); 7] = [
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/shore.jpg")),
        1050. / 1573.,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/ridge.jpg")),
        1.5,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/desert.jpg")),
        1.5,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/woods.jpg")),
        1050. / 725.,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/garden.jpg")),
        1050. / 699.,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/coast.jpg")),
        1050. / 1575.,
    ),
    (
        ImageAsset::new(include_bytes!("../../framebank/assets/alpine.jpg")),
        1.5,
    ),
];
const DECK_PHOTOS: [usize; 6] = [6, 2, 5, 4, 1, 3];

#[component]
pub fn demo(cx: &mut UiContext, stage: Color) {
    let active = cx.state(|| 0usize);
    let selected = active.get();
    let cloth = cx.state(ClothMotion::default);
    let mut simulation = cloth.get();
    button_base(cx, "Drag the cloth photo")
        .width(STAGE[0])
        .height(STAGE[1])
        .position(Position::Relative)
        .children(|cx| {
            let pointer = cx
                .pointer_fraction()
                .filter(|_| cx.pressed())
                .map(|uv| std::array::from_fn(|axis| (uv[axis] - 0.5) * STAGE[axis]));
            simulation.update(cx, pointer, CARD);
            let surface = ClothSurface::new(STAGE, CARD, stage).radius(21.);
            photo_surface(cx, selected, CARD, surface, &simulation);
        });
    row(cx).gap(8).align(Align::Center).children(|cx| {
        if button(cx).text("Previous").clicked() {
            active.set((selected + 2) % 3);
            simulation = ClothMotion::default();
        }
        text!(cx, "{} / {}", selected + 1, 3).color(Color::Muted);
        if button(cx).text("Next").clicked() {
            active.set((selected + 1) % 3);
            simulation = ClothMotion::default();
        }
    });
    cloth.set(simulation);
}

#[component]
fn photo_surface(
    cx: &mut UiContext,
    index: usize,
    card: [f32; 2],
    surface: ClothSurface,
    cloth: &ClothMotion,
) {
    let (photo, aspect) = &PHOTOS[index];
    let cover_height = card[1].max(card[0] / aspect);
    let cover_width = cover_height * aspect;
    cloth_surface(cx, surface, cloth, |cx| {
        column(cx)
            .absolute(
                (card[0] - cover_width) * 0.5,
                (card[1] - cover_height) * 0.5,
            )
            .width(cover_width)
            .height(cover_height)
            .children(|cx| {
                image(cx, photo).size(cover_width, cover_height);
            });
    });
}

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

    #[component]
    pub fn show(&mut self, cx: &mut UiContext, width: f32, height: f32, card_width: f32, rgb: u32) {
        let card = [card_width, card_width / 0.70];
        let pitch = card_width * 1.10;
        let stage = [card[0] + 104., card[1] + 100.];

        button_base(cx, "Swipe or drag the photos")
            .width(width)
            .height(height)
            .position(Position::Relative)
            .clip(true)
            .children(|cx| {
                let pointer = cx
                    .pointer_fraction()
                    .filter(|_| cx.pressed())
                    .map(|point| [point[0] * width, (point[1] - 0.5) * height]);
                let carousel = &mut self.carousel;
                if let Some(point) = pointer.filter(|_| carousel.drag_origin().is_none()) {
                    let slot =
                        (carousel.position() + (point[0] - width * 0.5) / pitch).round() as i32;
                    if slot != self.folding {
                        self.cloth = ClothMotion::default();
                        self.folding = slot;
                    }
                }
                carousel.update(cx, pointer, pitch);
                let position = carousel.position();
                let origin = carousel.drag_origin().unwrap_or(position);
                let center = width * 0.5 + (self.folding as f32 - origin) * pitch;
                self.cloth
                    .update(cx, pointer.map(|p| [p[0] - center, p[1]]), card);
                let flat = ClothMotion::default();
                let front = position.round() as i32;
                let radius = ((width + stage[0]) / (2. * pitch)).ceil() as i32;
                let order = (front - radius..=front + radius)
                    .filter(|&i| i != front)
                    .chain([front]);
                for slot in order {
                    let Some(index) = carousel.index_at(slot) else {
                        continue;
                    };
                    let offset = (slot as f32 - position) * pitch;
                    let x = (width - stage[0]) * 0.5 + offset;
                    if x >= width || x + stage[0] <= 0. {
                        continue;
                    }
                    let tilt = [-0.052, 0.070, -0.044, 0.096, -0.070, 0.052][index];
                    let surface = ClothSurface::new(stage, card, Color::Literal(rgb))
                        .radius(21.)
                        .rotation(tilt)
                        .visible_x(-x, width - x);
                    let y =
                        (height - stage[1]) * 0.5 + if index.is_multiple_of(2) { 5. } else { -5. };
                    let cloth = if slot == self.folding {
                        &self.cloth
                    } else {
                        &flat
                    };
                    cx.keyed(slot as u64, |cx| {
                        column(cx)
                            .absolute((width - stage[0]) * 0.5, y)
                            .translate(offset, 0.)
                            .width(stage[0])
                            .height(stage[1])
                            .children(|cx| {
                                photo_surface(cx, DECK_PHOTOS[index], card, surface, cloth);
                            });
                    });
                }
            });
        row(cx)
            .height(24.)
            .padding_x(5)
            .radius(12.)
            .background(Color::Literal(0x161618))
            .gap(0)
            .align(Align::Center)
            .justify(Justify::Center)
            .children(|cx| {
                for index in 0..self.carousel.item_count() {
                    cx.keyed(index as u64, |cx| {
                        let Some(target) = self.carousel.nearest_slot(index) else {
                            return;
                        };
                        let opacity = 0.30
                            + 0.70
                                * (1. - (self.carousel.position() - target as f32).abs()).max(0.);
                        let title = format!("Photo {}", index + 1);
                        let response = button_base(cx, title)
                            .width(17.)
                            .height(24.)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .children(|cx| {
                                column(cx)
                                    .width(8.)
                                    .height(8.)
                                    .radius(4.)
                                    .opacity(opacity)
                                    .background(Color::Literal(0xffffff))
                                    .end();
                            });
                        if response.clicked() {
                            self.carousel.select(index);
                            cx.request_animation_frame();
                        }
                    });
                }
            });
    }
}
