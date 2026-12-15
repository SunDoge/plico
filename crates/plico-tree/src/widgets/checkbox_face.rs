//! Checkbox paint geometry follows MyGO ui/feedback.go and ui/widgets.go at
//! e577a4d76f94326295a74b8d543c10faebe784f0 (third_party/mygo-LICENSE).
use kurbo::{Affine, BezPath, Cap, Join, Rect, Stroke};
use peniko::Fill;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use crate::{Color, PaintCx, style::resolve_color};

pub(super) fn paint(
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
    bounds: Rect,
    marks: [f32; 2],
    disabled: bool,
) {
    let theme = cx.theme();
    let accent = resolve_color(theme, Color::Accent);
    let on_accent = resolve_color(theme, Color::OnAccent);
    let unit = f64::from(theme.metrics.space(1));
    let size = bounds.width();
    let (x, y) = (bounds.x0, bounds.y0);
    let radii = CornerRadii::uniform(unit as f32);
    // Keep the contour and its inset ring at the origin so both can reuse
    // the renderer's recorded paths while the label or the fill changes.
    let placement = Affine::translate(bounds.origin().to_vec2());
    let face = bounds.size().to_rect();

    let [check, mixed] = marks;
    let amount = (check + mixed).clamp(0., 1.);
    let surface = resolve_color(theme, Color::Surface);
    let background = peniko::Color::new(std::array::from_fn(|i| {
        surface.components[i] + (accent.components[i] - surface.components[i]) * amount
    }));
    scene.draw_box_fill(placement, face, radii, 1., background);
    if amount < 1. {
        let border = if cx.hovered() && !disabled {
            accent
        } else {
            let border = resolve_color(theme, Color::Border).components;
            let text = resolve_color(theme, Color::Foreground).components;
            peniko::Color::new(std::array::from_fn(|i| border[i] * 0.75 + text[i] * 0.25))
        };
        let width = plico_renderer::scene::snap_border_width(1., cx.device_scale());
        scene.draw_inside_border(
            placement,
            face,
            radii,
            1.,
            width,
            border.multiply_alpha(1. - amount),
        );
    }
    if check > 0. {
        let mut mark = BezPath::new();
        mark.move_to((x + size * 0.22, y + size * 0.52));
        mark.line_to((x + size * 0.42, y + size * 0.71));
        mark.line_to((x + size * 0.78, y + size * 0.31));
        let stroke = Stroke::new(unit * 0.5)
            .with_caps(Cap::Round)
            .with_join(Join::Round);
        scene.stroke(
            &stroke,
            Affine::IDENTITY,
            on_accent.multiply_alpha(check),
            None,
            &mark,
        );
    }
    if mixed > 0. {
        let mid = bounds.center().y;
        let dash = Rect::new(x + size * 0.25, mid - 1., x + size * 0.75, mid + 1.);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            on_accent.multiply_alpha(mixed),
            None,
            &dash,
        );
    }
    if cx.focus_visible() && !disabled {
        let ring = corner_shape(
            bounds.inset(1.5),
            CornerRadii::uniform((unit + 1.5) as f32),
            1.,
        );
        let focus = resolve_color(theme, Color::Focus);
        scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, focus, None, &ring);
    }
}
