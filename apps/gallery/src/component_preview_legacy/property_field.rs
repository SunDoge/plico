//! Display a label and value in a property grid.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width(246.).gap(8) + |cx| {
        property_field(cx, "Width", "1024 px");
        property_field(cx, "Height", "768 px");
        property_field(cx, "Color space", "sRGB");
    };
}
