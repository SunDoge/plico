//! Checkbox paint geometry follows MyGO ui/feedback.go and ui/widgets.go at
//! e577a4d76f94326295a74b8d543c10faebe784f0 (third_party/mygo-LICENSE).
use kurbo::{Affine, BezPath, Cap, Join, Rect, Stroke};
use peniko::Fill;
use plico::CheckState;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use crate::{Color, PaintCx, style::resolve_color};

pub(super) fn paint(
    cx: &mut PaintCx<'_>,
    scene: &mut Scene,
    x: f64,
    state: CheckState,
    disabled: bool,
) {
    let theme = cx.theme();
    let accent = resolve_color(theme, Color::Accent);
    let on_accent = resolve_color(theme, Color::OnAccent);
    let unit = f64::from(theme.metrics.space(1));
    let size = unit * 4.;
    let y = cx.rect().center().y - size * 0.5;
    let bounds = Rect::new(x, y, x + size, y + size);
    let radii = CornerRadii::uniform(unit as f32);
    let shape = corner_shape(bounds, radii, 1.);

    if state == CheckState::Off {
        let surface = resolve_color(theme, Color::Surface);
        scene.fill(Fill::NonZero, Affine::IDENTITY, surface, None, &shape);
        let border = if cx.hovered() && !disabled {
            accent
        } else {
            let border = resolve_color(theme, Color::Border).components;
            let text = resolve_color(theme, Color::Foreground).components;
            peniko::Color::new(std::array::from_fn(|i| border[i] * 0.75 + text[i] * 0.25))
        };
        let outline = corner_shape(
            bounds.inset(-0.5),
            CornerRadii::uniform((unit - 0.5) as f32),
            1.,
        );
        scene.stroke(&Stroke::new(1.), Affine::IDENTITY, border, None, &outline);
    } else {
        scene.fill(Fill::NonZero, Affine::IDENTITY, accent, None, &shape);
        match state {
            CheckState::On => {
                let mut mark = BezPath::new();
                mark.move_to((x + size * 0.22, y + size * 0.52));
                mark.line_to((x + size * 0.42, y + size * 0.71));
                mark.line_to((x + size * 0.78, y + size * 0.31));
                let stroke = Stroke::new(unit * 0.5)
                    .with_caps(Cap::Round)
                    .with_join(Join::Round);
                scene.stroke(&stroke, Affine::IDENTITY, on_accent, None, &mark);
            }
            CheckState::Mixed => {
                let mid = bounds.center().y;
                let dash = Rect::new(x + size * 0.25, mid - 1., x + size * 0.75, mid + 1.);
                scene.fill(Fill::NonZero, Affine::IDENTITY, on_accent, None, &dash);
            }
            CheckState::Off => unreachable!(),
        }
    }
    if cx.focused() && !disabled {
        let ring = corner_shape(
            bounds.inset(1.5),
            CornerRadii::uniform((unit + 1.5) as f32),
            1.,
        );
        let focus = resolve_color(theme, Color::Focus);
        scene.stroke(&Stroke::new(1.5), Affine::IDENTITY, focus, None, &ring);
    }
}
