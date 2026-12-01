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

pub(super) struct AxisPlacement {
    pub start: f32,
    pub available: f32,
    pub origin: f32,
    pub flipped: bool,
}

/// Try the requested pair, mirror it when that overflows less, then fit
/// within the viewport. Opposite edges reserve room for the anchor and gap.
pub(super) fn place_axis(
    target: [f32; 2],
    points: [f32; 2],
    size: f32,
    gap: f32,
    bounds: [f32; 2],
) -> AxisPlacement {
    let [at, own] = points;
    let [near, far] = bounds;
    let beside = (at - own).abs() == 1.;
    let available = if beside {
        let before = (target[0] - gap).clamp(near, far) - near;
        let after = far - (target[1] + gap).clamp(near, far);
        before.max(after)
    } else {
        far - near
    };
    let size = size.min(available);
    let offset = if beside { gap * (at - own) } else { 0. };
    let position = |at, own, offset| target[0] + at * (target[1] - target[0]) - own * size + offset;
    let overflow = |start: f32| (near - start).max(0.) + (start + size - far).max(0.);
    let preferred = position(at, own, offset);
    let mirrored = position(1. - at, 1. - own, -offset);
    let flipped = overflow(mirrored) < overflow(preferred);
    let (start, origin) = if flipped {
        (mirrored, 1. - own)
    } else {
        (preferred, own)
    };
    AxisPlacement {
        start: start.clamp(near, far - size),
        available,
        origin,
        flipped,
    }
}
