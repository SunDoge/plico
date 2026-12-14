use super::*;

fn windows(bounds: impl IntoIterator<Item = Option<Rect>>) -> GlyphWindows {
    GlyphWindows::from_windows(
        bounds
            .into_iter()
            .map(|ink| Window {
                scene: Scene::new(),
                ink,
            })
            .collect(),
    )
}

#[test]
fn bands_preserve_linear_visibility_and_paint_order() {
    for unknown_ink in [false, true] {
        let windows = windows((0..1031).map(|index| {
            let y = f64::from(index) * 20.;
            match index {
                42 => Some(Rect::ZERO),
                711 if unknown_ink => None,
                805 => Some(Rect::new(-10., 1020., 11., y + 120.)),
                912 => Some(Rect::new(300., y, 401., y + 15.)),
                _ => Some(Rect::new(0., y, 100., y + 30.)),
            }
        }));
        assert!(!windows.bands.is_empty());
        let visible = |window: &&Window, viewport| {
            window
                .ink
                .is_none_or(|ink| !ink.is_zero_area() && !ink.intersect(viewport).is_zero_area())
        };
        for y in (-5..1040).map(|row| f64::from(row) * 20. + 0.5) {
            let viewport = Rect::new(0., y, 240., y + 85.);
            let mut actual = windows
                .candidates(viewport)
                .iter()
                .filter(|w| visible(w, viewport));
            for window in windows.windows.iter().filter(|w| visible(w, viewport)) {
                assert!(
                    actual
                        .next()
                        .is_some_and(|value| std::ptr::eq(window, value)),
                    "{y}"
                );
            }
            assert!(actual.next().is_none(), "{y}");
        }
    }
}
