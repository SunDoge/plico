//! Shared photo fixtures for Gallery previews and interactive scenes.

use plico::ImageAsset;

pub(crate) static ARCHITECTURE: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/architecture.jpg"));
pub(crate) static GARDEN: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/garden.jpg"));
pub(crate) static SHORE: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/shore.jpg"));
pub(crate) static WOODS: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/woods.jpg"));
pub(crate) static ALPINE: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/alpine.jpg"));
pub(crate) static DESERT: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/desert.jpg"));

pub(crate) static RIDGE: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/ridge.jpg"));
pub(crate) static COAST: ImageAsset =
    ImageAsset::new(include_bytes!("../../framebank/assets/coast.jpg"));

pub(crate) static PHOTO_LIBRARY: &[(&str, &ImageAsset)] = &[
    ("Architecture", &ARCHITECTURE),
    ("Garden", &GARDEN),
    ("Shore", &SHORE),
    ("Woodland", &WOODS),
    ("Alpine", &ALPINE),
    ("Desert", &DESERT),
];
