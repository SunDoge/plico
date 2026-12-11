use plico::ImageAsset;

static ARCHITECTURE: ImageAsset =
    ImageAsset::new(include_bytes!("../../../framebank/assets/architecture.jpg"));
static GARDEN: ImageAsset = ImageAsset::new(include_bytes!("../../../framebank/assets/garden.jpg"));
static SHORE: ImageAsset = ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
static WOODS: ImageAsset = ImageAsset::new(include_bytes!("../../../framebank/assets/woods.jpg"));
static ALPINE: ImageAsset = ImageAsset::new(include_bytes!("../../../framebank/assets/alpine.jpg"));
static DESERT: ImageAsset = ImageAsset::new(include_bytes!("../../../framebank/assets/desert.jpg"));

pub(super) static PHOTOS: &[(&str, &ImageAsset)] = &[
    ("Architecture", &ARCHITECTURE),
    ("Garden", &GARDEN),
    ("Shore", &SHORE),
    ("Woodland", &WOODS),
    ("Alpine", &ALPINE),
    ("Desert", &DESERT),
];
