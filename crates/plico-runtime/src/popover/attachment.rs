//! Point attachment follows MyGO ui/layout.go (MIT, 74c3f26d8725e839a611e7ce0ef38388a906db20).
use plico::LayoutStyle;

pub(super) fn edges(layout: LayoutStyle, viewport: [f32; 2]) -> [f32; 2] {
    let margin = layout
        .popup_edge_margin
        .unwrap_or(if layout.popup_attachment.is_some() {
            4.
        } else {
            8.
        });
    viewport.map(|extent| margin.min(extent / 2.))
}

pub(super) use plico::popup_attachment::place_axis;
