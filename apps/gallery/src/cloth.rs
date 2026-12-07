//! Spring-grid photo demo, inspired by rit3zh/glass-reflection-android (MIT).
use plico::{ImageAsset, prelude::*};

mod retained;
pub(crate) use retained::RetainedCloth;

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
#[cfg(feature = "host")]
mod deck;
#[cfg(feature = "host")]
pub use deck::Deck;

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
