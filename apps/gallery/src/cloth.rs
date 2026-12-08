//! Spring-grid photo demo, inspired by rit3zh/glass-reflection-android (MIT).
use plico::ImageAsset;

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
