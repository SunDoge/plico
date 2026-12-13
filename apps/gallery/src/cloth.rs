//! Spring-grid photo demo, inspired by rit3zh/glass-reflection-android (MIT).
use plico::ImageAsset;

use crate::demo_photos::{ALPINE, COAST, DESERT, GARDEN, RIDGE, SHORE, WOODS};

mod retained;
pub(crate) use retained::RetainedCloth;

const CARD: [f32; 2] = [152., 160.];
const STAGE: [f32; 2] = [220., 197.];

// Reuse the repository's existing Unsplash photo fixtures.
static PHOTOS: [(&ImageAsset, f32); 7] = [
    (&SHORE, 1050. / 1573.),
    (&RIDGE, 1.5),
    (&DESERT, 1.5),
    (&WOODS, 1050. / 725.),
    (&GARDEN, 1050. / 699.),
    (&COAST, 1050. / 1575.),
    (&ALPINE, 1.5),
];
#[cfg(feature = "host")]
mod deck;
#[cfg(feature = "host")]
pub use deck::Deck;
