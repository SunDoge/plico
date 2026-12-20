use super::slider;
use crate::{Color, PaintCx, Scene, Ui, style::resolve_color};
use kurbo::{Circle, Rect, RoundedRect, Stroke};

/// Zero-based binding with a one-based accessible range. Hide the indicator
/// when there is no alternative page. The host owns the collection.
pub fn page_control<'a>(label: &'a str, page: &'a mut usize, count: usize) -> PageControl<'a> {
    PageControl { label, page, count }
}

#[must_use]
pub struct PageControl<'a> {
    label: &'a str,
    page: &'a mut usize,
    count: usize,
}

impl PageControl<'_> {
    pub fn show(self, ui: &mut Ui) -> bool {
        if self.count < 2 {
            return false;
        }
        let dots = Dots {
            count: self.count,
            rtl: ui.env::<plico::Direction>() == Some(&plico::Direction::Rtl),
        };
        let current = (*self.page).min(self.count - 1);
        let mut value = (current + 1) as f64;
        let mut control = slider(self.label, &mut value, 1. ..=self.count as f64)
            .step(1.)
            .width(dots.visible() as f32 * 14.)
            .height(24.);
        control.pages = Some(dots);
        control.show(ui);
        let next = (value as usize).saturating_sub(1).min(self.count - 1);
        if next == current {
            return false;
        }
        *self.page = next;
        ui.request_rebuild();
        true
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Dots {
    count: usize,
    pub rtl: bool,
}

impl Dots {
    fn visible(self) -> usize {
        self.count.min(9)
    }
    fn start(self, value: f64) -> usize {
        (value as usize)
            .saturating_sub(1 + self.visible() / 2)
            .min(self.count - self.visible())
    }
    pub fn value_at(self, rect: Rect, x: f64, value: f64) -> f64 {
        if rect.width() <= 0. {
            return value;
        }
        let at = if self.rtl { rect.x1 - x } else { x - rect.x0 };
        let slot = ((at / rect.width() * self.visible() as f64) as usize).min(self.visible() - 1);
        (1 + self.start(value) + slot) as f64
    }
    pub fn paint(self, cx: &PaintCx, scene: &mut Scene, value: f64) {
        let rect = cx.rect();
        let start = self.start(value);
        let pitch = rect.width() / self.visible() as f64;
        for i in 0..self.visible() {
            let active = start + i + 1 == value as usize;
            let edge = (i == 0 && start > 0)
                || (i + 1 == self.visible() && start + self.visible() < self.count);
            let radius: f64 = if edge { 2. } else { 3. };
            let offset = pitch * (i as f64 + 0.5);
            let x = if self.rtl {
                rect.x1 - offset
            } else {
                rect.x0 + offset
            };
            let ink = if active {
                resolve_color(cx.theme(), Color::Foreground)
            } else {
                resolve_color(cx.theme(), Color::Muted).multiply_alpha(
                    if cx.display_preferences().high_contrast {
                        0.8
                    } else {
                        0.42
                    },
                )
            };
            scene.fill_shape(
                ink,
                &Circle::new((x, rect.center().y), radius.min(pitch * 0.45)),
            );
        }
        if cx.focus_visible() {
            scene.stroke_shape(
                &Stroke::new(2.),
                resolve_color(cx.theme(), Color::Focus),
                &RoundedRect::from_rect(rect.inset(-1.), 11.),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_hits_match_the_visible_window_even_with_many_pages() {
        let rect = Rect::new(20., 0., 146., 24.);
        for rtl in [false, true] {
            let dots = Dots { count: 500, rtl };
            for (value, start) in [(1., 1), (250., 246), (500., 492)] {
                for i in 0..9 {
                    let offset = f64::from(i) * 14. + 7.;
                    let x = if rtl {
                        rect.x1 - offset
                    } else {
                        rect.x0 + offset
                    };
                    assert_eq!(dots.value_at(rect, x, value), f64::from(start + i));
                }
            }
        }
    }
}
