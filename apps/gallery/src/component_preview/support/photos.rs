use plico::ImageAsset;
use plico_tree::{prelude::*, widgets::ImageView};

pub(in crate::component_preview) fn framed_photo(asset: &ImageAsset) -> ImageView<'_> {
    image(asset).size(218., 158.).cover(true).radius(10.)
}

pub(in crate::component_preview) fn thumbnail(
    ui: &mut Ui<'_>,
    source: Option<NetImageSource<'_>>,
    label: &str,
    side: f32,
    options: NetImageOptions,
) {
    column()
        .size(side, side)
        .align(Align::Start)
        .show(ui, |ui| {
            if source.is_some() {
                net_image(source, options).aria_label(label).show(ui);
            }
        });
}
