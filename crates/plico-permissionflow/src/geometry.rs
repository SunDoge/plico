//! Guide placement in AppKit points, ported from permissionflow/flow.go.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn flip(self, height: f64) -> Self {
        Self {
            y: height - self.y - self.h,
            ..self
        }
    }
    fn intersection(self, other: Self) -> f64 {
        ((self.x + self.w).min(other.x + other.w) - self.x.max(other.x)).max(0.)
            * ((self.y + self.h).min(other.y + other.h) - self.y.max(other.y)).max(0.)
    }
    pub fn screen(self, screens: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut best = None;
        let mut area = -1.;
        for screen in screens {
            let visible = self.intersection(screen);
            if visible > area {
                best = Some(screen);
                area = visible;
            }
        }
        best
    }
    pub fn panel(self, screen: Self, h: f64) -> Self {
        let w = (self.w - 230.).max(240.).min((screen.w - 24.).max(0.));
        let x = (self.x + 230.)
            .min(screen.x + screen.w - w - 12.)
            .max(screen.x + 12.);
        let y = (self.y - h)
            .min(screen.y + screen.h - h - 12.)
            .max(screen.y + 12.);
        Self { x, y, w, h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }
    #[test]
    fn window_server_coordinates_align_under_settings_page_and_stay_inside_visible_screen() {
        let screen = r(0., 0., 1512., 944.);
        let settings = r(300., 100., 715., 600.).flip(982.);
        assert_eq!(settings, r(300., 282., 715., 600.));
        assert_eq!(settings.panel(screen, 104.), r(530., 178., 485., 104.));
        assert_eq!(
            r(1400., 20., 715., 600.).panel(screen, 104.),
            r(1015., 12., 485., 104.)
        );
        let right = r(1512., -200., 1920., 1050.);
        for (window, want) in [
            (r(1600., 100., 700., 500.), right),
            (r(1400., 100., 200., 500.), screen),
            (r(-5000., 0., 10., 10.), screen),
        ] {
            assert_eq!(window.screen([screen, right]), Some(want));
        }
    }
}
