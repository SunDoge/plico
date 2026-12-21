use crate::{Palette, Type};
use plico::SvgAsset;
use plico_tree::{prelude::*, widgets::TextInputResponse};

/// Outlined field retaining the host editor, text selection, IME and focus ring.
pub fn text_field<'a>(
    label: &'a str,
    value: &'a mut String,
) -> impl Component<Response = TextInputResponse> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        column()
            .width_full()
            .gap(4.)
            .show(ui, |ui| {
                Type::BodySmall
                    .text(label)
                    .semantic_hidden()
                    .color(p.on_surface_variant)
                    .show(ui);
                text_input(label, value)
                    .width_full()
                    .height(56.)
                    .padding_x(16.)
                    .radius(4.)
                    .font_size(16.)
                    .border(1., p.outline)
                    .color(p.on_surface)
                    .background(p.surface)
                    .show(ui)
            })
            .inner
    })
}

/// Search field with a persistent accessible name and a conditional clear action.
pub fn search_bar<'a>(
    label: &'a str,
    value: &'a mut String,
    asset: &'a SvgAsset,
) -> impl Component<Response = TextInputResponse> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        row()
            .width_full()
            .capsule(56.)
            .shrink(0.)
            .background(p.surface_high)
            .padding_left(16.)
            .padding_right(8.)
            .gap(12.)
            .align(Align::Center)
            .show(ui, |ui| {
                icon(asset)
                    .size(24., 24.)
                    .color(p.on_surface_variant)
                    .show(ui);
                let mut response = text_input(label, value)
                    .placeholder(label)
                    .font_size(16.)
                    .min_width(0.)
                    .width(0.)
                    .grow(1.)
                    .height(56.)
                    .padding_zero()
                    .borderless()
                    .background(Color::Rgba(0))
                    .color(p.on_surface)
                    .show(ui);
                if !value.is_empty()
                    && !response.composing
                    && crate::icon_button("Clear search", &plico::icons::X)
                        .variant(crate::ButtonVariant::Text)
                        .show(ui)
                        .clicked()
                {
                    value.clear();
                    response.changed = true;
                    ui.request_rebuild();
                }
                response
            })
            .inner
    })
}
